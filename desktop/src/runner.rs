use crate::commands::AppState;
use crate::error::{AviError, AviResult};
use crate::models::{
    ActiveTaskInfo, AppStateKind, AttachmentInput, ChatMessage, MessageRole, RunPromptRequest,
    SteerAck, SteerDirective, SteerMode, StreamEvent, TaskTrail, TaskTrailStep, ToolActivity,
};
use crate::orchestrator::Orchestrator;
use crate::platform;
use crate::providers::ExecutionContext;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

pub struct ActiveTaskHandle {
    pub info: ActiveTaskInfo,
    pub cancel_token: CancellationToken,
    pub steer_tx: mpsc::UnboundedSender<SteerDirective>,
    pub queued_steers: Arc<AtomicUsize>,
}

pub fn steer_active_task(
    app: &AppHandle,
    state: &AppState,
    directive: SteerDirective,
) -> AviResult<SteerAck> {
    let trimmed = directive.text.trim().to_string();
    if directive.mode != SteerMode::Cancel && trimmed.is_empty() {
        return Err(AviError::Message(
            "Steering directive cannot be empty".to_string(),
        ));
    }

    let mut tasks = state
        .active_tasks
        .lock()
        .map_err(|_| AviError::Message("Failed to acquire active tasks lock".to_string()))?;

    if directive.mode == SteerMode::Cancel {
        if let Some(handle) = tasks.remove(&directive.task_id) {
            handle.cancel_token.cancel();
            let _ = app.emit(
                "avi://steer-applied",
                StreamEvent::SteerApplied {
                    task_id: directive.task_id.clone(),
                    conversation_id: handle.info.conversation_id.clone(),
                    mode: SteerMode::Cancel,
                    text: trimmed,
                },
            );
            return Ok(SteerAck {
                task_id: directive.task_id,
                mode: SteerMode::Cancel,
                accepted: true,
                queued_count: 0,
                message: Some("Active run cancelled".to_string()),
            });
        }
        return Ok(SteerAck {
            task_id: directive.task_id,
            mode: SteerMode::Cancel,
            accepted: false,
            queued_count: 0,
            message: Some("No active run found".to_string()),
        });
    }

    let Some(handle) = tasks.get(&directive.task_id) else {
        return Ok(SteerAck {
            task_id: directive.task_id,
            mode: directive.mode,
            accepted: false,
            queued_count: 0,
            message: Some("No active run found".to_string()),
        });
    };

    let normalized = SteerDirective {
        task_id: directive.task_id.clone(),
        mode: directive.mode,
        text: trimmed.clone(),
    };
    handle
        .steer_tx
        .send(normalized)
        .map_err(|_| AviError::Message("Active run steering channel is closed".to_string()))?;
    let queued_count = handle.queued_steers.fetch_add(1, Ordering::SeqCst) + 1;

    if directive.mode == SteerMode::Redirect {
        handle.cancel_token.cancel();
    }

    let _ = app.emit(
        "avi://steer-applied",
        StreamEvent::SteerApplied {
            task_id: directive.task_id.clone(),
            conversation_id: handle.info.conversation_id.clone(),
            mode: directive.mode,
            text: trimmed,
        },
    );

    Ok(SteerAck {
        task_id: directive.task_id,
        mode: directive.mode,
        accepted: true,
        queued_count,
        message: None,
    })
}

fn compact_tool_label(tool: &ToolActivity) -> Option<String> {
    let raw = if tool.title.trim().is_empty() {
        tool.name.trim()
    } else {
        tool.title.trim()
    };
    if raw.is_empty() || raw.to_ascii_lowercase().contains("avi-desktop-mcp") {
        return None;
    }
    if raw.contains(" --") || raw.contains("&&") || raw.contains(" | ") || raw.contains('{') {
        return None;
    }

    let mut cleaned_tokens: Vec<String> = Vec::new();
    for token in raw.split_whitespace() {
        if token.starts_with('-') {
            continue;
        }
        let unprefixed = token
            .strip_prefix("avi_")
            .or_else(|| token.strip_prefix("mcp__"))
            .unwrap_or(token);
        let base = if unprefixed.contains('/') || unprefixed.contains('\\') {
            unprefixed
                .rsplit(&['/', '\\'])
                .find(|part| !part.is_empty())
                .unwrap_or(unprefixed)
        } else {
            unprefixed
        };
        let normalized = if base.contains('_') && !base.contains('.') {
            base.replace('_', " ")
        } else {
            base.to_string()
        };
        let trimmed = normalized.trim();
        if !trimmed.is_empty() {
            cleaned_tokens.push(trimmed.to_string());
        }
        if cleaned_tokens.len() >= 3 {
            break;
        }
    }

    let joined = cleaned_tokens.join(" ");
    let final_str = joined.trim();
    if final_str.is_empty() || final_str.chars().count() > 24 {
        None
    } else {
        Some(final_str.to_string())
    }
}

pub async fn execute_prompt_task(
    app: &AppHandle,
    state: &AppState,
    request: RunPromptRequest,
) -> AviResult<ActiveTaskInfo> {
    crate::voice::stop_all_speech();
    let mut settings = state.storage.load_settings()?;
    let provider_id = request
        .provider_id
        .clone()
        .unwrap_or_else(|| settings.active_provider_id.clone());
    let mut provider = state
        .storage
        .get_provider(&provider_id)?
        .ok_or_else(|| AviError::NotFound(format!("Provider {provider_id}")))?;

    if !provider.enabled {
        return Err(AviError::Provider(format!(
            "{} is disabled in Settings",
            provider.name
        )));
    }

    let mut model_id = request
        .model_id
        .clone()
        .or_else(|| settings.active_model_id.clone())
        .or_else(|| provider.default_model.clone())
        .or_else(|| {
            crate::providers::pick_preferred_default_model(provider.kind, &provider.models)
        });

    if model_id.is_none() {
        let connector = state.registry.connector_for(provider.kind);
        if connector.capabilities(&provider).model_discovery {
            if let Ok(discovered) = connector.discover_models(&provider).await {
                if !discovered.is_empty() {
                    let picked =
                        crate::providers::pick_preferred_default_model(provider.kind, &discovered);
                    provider.models = discovered;
                    if provider.default_model.is_none() {
                        provider.default_model = picked.clone();
                    }
                    provider.updated_at = Utc::now().to_rfc3339();
                    let _ = state.storage.upsert_provider(&provider);
                    model_id = picked;
                    let _ = app.emit("avi://providers-updated", ());
                }
            }
        }
    }
    let project_dir = request
        .project_dir
        .clone()
        .or_else(|| settings.active_project_dir.clone());
    let execution_mode = request.execution_mode.unwrap_or(settings.execution_mode);

    let conversation_id = match request.conversation_id.clone() {
        Some(cid) => {
            if state.storage.get_conversation(&cid)?.is_none() {
                let title: String = request.prompt.chars().take(48).collect();
                state.storage.create_conversation(
                    &cid,
                    &title,
                    &provider_id,
                    model_id.as_deref(),
                    project_dir.as_deref(),
                )?;
                let _ = app.emit("avi://conversations-updated", ());
            }
            cid
        }
        None => {
            let cid = Uuid::new_v4().to_string();
            let title: String = request.prompt.chars().take(48).collect();
            state.storage.create_conversation(
                &cid,
                &title,
                &provider_id,
                model_id.as_deref(),
                project_dir.as_deref(),
            )?;
            let _ = app.emit("avi://conversations-updated", ());
            cid
        }
    };

    if settings.last_conversation_id.as_deref() != Some(conversation_id.as_str()) {
        settings.last_conversation_id = Some(conversation_id.clone());
        let _ = state.storage.save_settings(&settings);
        let _ = app.emit("avi://settings-updated", &settings);
    }

    let external_session_id = state
        .storage
        .get_conversation(&conversation_id)?
        .and_then(|c| c.external_session_id);

    let stored_attachments: Vec<AttachmentInput> = request
        .attachments
        .iter()
        .map(|a| AttachmentInput {
            kind: a.kind,
            label: a.label.clone(),
            text_content: a.text_content.clone(),
            image_base64: None,
            mime_type: a.mime_type.clone(),
        })
        .collect();

    let user_msg = ChatMessage {
        id: Uuid::new_v4().to_string(),
        conversation_id: conversation_id.clone(),
        role: MessageRole::User,
        content: request.prompt.clone(),
        thinking: None,
        provider_id: Some(provider_id.clone()),
        model_id: model_id.clone(),
        tools: Vec::new(),
        attachments: stored_attachments,
        usage: None,
        created_at: Utc::now().to_rfc3339(),
    };
    state.storage.append_message(&user_msg)?;

    let history = state.storage.get_messages(&conversation_id)?;
    let mut mcp_servers = state.storage.list_mcp_servers()?;
    if settings.privacy.allow_window_orchestration {
        let mcp_url = state.desktop_mcp_url.lock().ok().and_then(|g| g.clone());
        if let Some(url) = mcp_url {
            mcp_servers.push(crate::models::McpServerConfig {
                id: "avi-desktop".to_string(),
                name: "avi-desktop".to_string(),
                transport: crate::models::McpTransport::Http,
                command: None,
                args: Vec::new(),
                url: Some(url),
                env_vars: HashMap::new(),
                enabled: true,
                tools: Vec::new(),
                updated_at: Utc::now().to_rfc3339(),
            });
        }
    }

    let task_id = Uuid::new_v4().to_string();
    let cancel_token = CancellationToken::new();
    let (steer_tx, mut steer_rx) = mpsc::unbounded_channel::<SteerDirective>();
    let queued_steers = Arc::new(AtomicUsize::new(0));
    let task_info = ActiveTaskInfo {
        task_id: task_id.clone(),
        conversation_id: conversation_id.clone(),
        provider_id: provider_id.clone(),
        model_id: model_id.clone(),
        started_at: Utc::now().to_rfc3339(),
        state: AppStateKind::Thinking,
    };

    if let Ok(mut tasks) = state.active_tasks.lock() {
        tasks.insert(
            task_id.clone(),
            ActiveTaskHandle {
                info: task_info.clone(),
                cancel_token: cancel_token.clone(),
                steer_tx,
                queued_steers: Arc::clone(&queued_steers),
            },
        );
    }

    let _ = state.storage.record_audit(
        "execution",
        &format!("Started task via {}", provider.name),
        model_id.as_deref(),
    );

    let assistant_msg_id = Uuid::new_v4().to_string();
    let _ = app.emit(
        "avi://stream",
        StreamEvent::Started {
            task_id: task_id.clone(),
            conversation_id: conversation_id.clone(),
            message_id: assistant_msg_id.clone(),
        },
    );
    state
        .orchestrator
        .set_state(app, AppStateKind::Thinking, None);

    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<StreamEvent>();
    let app_for_events = app.clone();
    let orch_for_events = Arc::clone(&state.orchestrator);
    let storage_for_events = Arc::clone(&state.storage);

    tauri::async_runtime::spawn(async move {
        let mut trail_steps: Vec<TaskTrailStep> = Vec::new();
        while let Some(ev) = ev_rx.recv().await {
            match &ev {
                StreamEvent::StateChanged { state, label, .. } => {
                    orch_for_events.set_state(&app_for_events, *state, label.clone());
                }
                StreamEvent::ToolCall { tool, .. } => {
                    let label = compact_tool_label(tool);
                    orch_for_events.set_state(
                        &app_for_events,
                        AppStateKind::Executing,
                        label.clone(),
                    );

                    let mapped_status = match tool.status.as_str() {
                        "completed" | "done" | "ok" => "ok",
                        "failed" | "error" | "blocked" | "denied" => "bad",
                        _ => "now",
                    };
                    let step_label = label.unwrap_or_else(|| tool.name.clone());
                    if let Some(existing) = trail_steps.iter_mut().find(|s| s.id == tool.id) {
                        existing.label = step_label;
                        existing.status = mapped_status.to_string();
                        existing.detail = tool.output_preview.clone();
                    } else {
                        for step in &mut trail_steps {
                            if step.status == "now" {
                                step.status = "ok".to_string();
                            }
                        }
                        trail_steps.push(TaskTrailStep {
                            id: tool.id.clone(),
                            label: step_label,
                            status: mapped_status.to_string(),
                            detail: tool.output_preview.clone(),
                        });
                    }
                    orch_for_events.set_task_trail(
                        &app_for_events,
                        Some(TaskTrail {
                            title: String::new(),
                            steps: trail_steps.clone(),
                            done: false,
                            expires_at_ms: None,
                        }),
                    );
                }
                StreamEvent::PermissionRequest { prompt, .. } => {
                    orch_for_events.set_state(
                        &app_for_events,
                        AppStateKind::AwaitingApproval,
                        Some(prompt.title.clone()),
                    );
                }
                StreamEvent::SessionBound {
                    conversation_id,
                    external_session_id,
                } => {
                    let _ = storage_for_events.update_conversation_session(
                        conversation_id,
                        Some(external_session_id),
                        None,
                    );
                }
                StreamEvent::TitleUpdated {
                    conversation_id,
                    title,
                } => {
                    let _ = storage_for_events.update_conversation_session(
                        conversation_id,
                        None,
                        Some(title),
                    );
                    let _ = app_for_events.emit("avi://conversations-updated", ());
                }
                _ => {}
            }
            let _ = app_for_events.emit("avi://stream", &ev);
        }
        if !trail_steps.is_empty() {
            for step in &mut trail_steps {
                if step.status == "now" || step.status == "pending" {
                    step.status = "ok".to_string();
                }
            }
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            orch_for_events.set_task_trail(
                &app_for_events,
                Some(TaskTrail {
                    title: String::new(),
                    steps: trail_steps,
                    done: true,
                    expires_at_ms: Some(now + 4200),
                }),
            );
        }
    });

    let registry = Arc::clone(&state.registry);
    let storage = Arc::clone(&state.storage);
    let orchestrator = Arc::clone(&state.orchestrator);
    let active_tasks = Arc::clone(&state.active_tasks);
    let permission_broker = Arc::clone(&state.permission_broker);
    let app_for_ctx = app.clone();
    let app_clone = app.clone();
    let task_id_clone = task_id.clone();
    let conv_id_clone = conversation_id.clone();

    let resolved_locale = platform::resolve_locale(&settings.voice.language);
    let is_first_turn = history.len() <= 2;
    let prompt_for_title = request.prompt.clone();

    let queued_steers_for_run = Arc::clone(&queued_steers);

    tauri::async_runtime::spawn(async move {
        let connector = registry.connector_for(provider.kind);
        let mut current_prompt = request.prompt;
        let mut current_history = history;
        let mut current_attachments = request.attachments;
        let mut current_ext_session = external_session_id;
        let mut current_cancel_token = cancel_token;
        let mut current_assistant_msg_id = assistant_msg_id;

        loop {
            let ctx = ExecutionContext {
                task_id: task_id_clone.clone(),
                conversation_id: conv_id_clone.clone(),
                prompt: current_prompt.clone(),
                history: current_history.clone(),
                model_id: model_id.clone(),
                project_dir: project_dir.clone(),
                execution_mode,
                attachments: std::mem::take(&mut current_attachments),
                mcp_servers: mcp_servers.clone(),
                external_session_id: current_ext_session.clone(),
                event_tx: ev_tx.clone(),
                cancel_token: current_cancel_token.clone(),
                permission_broker: Arc::clone(&permission_broker),
                app_handle: Some(app_for_ctx.clone()),
                locale: resolved_locale.clone(),
            };

            let result = connector.run_turn(&provider, ctx).await;

            let mut pending_steers: Vec<SteerDirective> = Vec::new();
            while let Ok(dir) = steer_rx.try_recv() {
                pending_steers.push(dir);
            }
            if !pending_steers.is_empty() {
                queued_steers_for_run.store(0, Ordering::SeqCst);
            }

            match result {
                Ok(outcome) => {
                    if let Some(ext) = &outcome.external_session_id {
                        current_ext_session = Some(ext.clone());
                        let _ =
                            storage.update_conversation_session(&conv_id_clone, Some(ext), None);
                    }
                    let assistant_msg = ChatMessage {
                        id: current_assistant_msg_id.clone(),
                        conversation_id: conv_id_clone.clone(),
                        role: MessageRole::Assistant,
                        content: outcome.text.clone(),
                        thinking: outcome.thinking,
                        provider_id: Some(provider.id.clone()),
                        model_id: model_id.clone(),
                        tools: outcome.tools,
                        attachments: Vec::new(),
                        usage: outcome.usage,
                        created_at: Utc::now().to_rfc3339(),
                    };
                    let _ = storage.append_message(&assistant_msg);

                    if !pending_steers.is_empty() {
                        let combined_steer = pending_steers
                            .iter()
                            .map(|d| d.text.trim())
                            .filter(|t| !t.is_empty())
                            .collect::<Vec<_>>()
                            .join("\n\n");
                        if !combined_steer.is_empty() {
                            let steer_user_msg = ChatMessage {
                                id: Uuid::new_v4().to_string(),
                                conversation_id: conv_id_clone.clone(),
                                role: MessageRole::User,
                                content: combined_steer.clone(),
                                thinking: None,
                                provider_id: Some(provider.id.clone()),
                                model_id: model_id.clone(),
                                tools: Vec::new(),
                                attachments: Vec::new(),
                                usage: None,
                                created_at: Utc::now().to_rfc3339(),
                            };
                            let _ = storage.append_message(&steer_user_msg);
                            current_history = storage
                                .get_messages(&conv_id_clone)
                                .unwrap_or(current_history);
                            current_prompt = combined_steer.clone();
                            current_assistant_msg_id = Uuid::new_v4().to_string();
                            current_cancel_token = CancellationToken::new();
                            if let Ok(mut tasks) = active_tasks.lock() {
                                if let Some(handle) = tasks.get_mut(&task_id_clone) {
                                    handle.cancel_token = current_cancel_token.clone();
                                }
                            }
                            let applied_mode = pending_steers
                                .last()
                                .map(|d| d.mode)
                                .unwrap_or(SteerMode::Inject);
                            let _ = app_clone.emit(
                                "avi://stream",
                                StreamEvent::SteerApplied {
                                    task_id: task_id_clone.clone(),
                                    conversation_id: conv_id_clone.clone(),
                                    mode: applied_mode,
                                    text: combined_steer,
                                },
                            );
                            orchestrator.set_state(
                                &app_clone,
                                AppStateKind::Thinking,
                                Some("Steering...".to_string()),
                            );
                            continue;
                        }
                    }

                    if let Ok(mut tasks) = active_tasks.lock() {
                        tasks.remove(&task_id_clone);
                    }

                    let _ = app_clone.emit(
                        "avi://stream",
                        StreamEvent::Completed {
                            task_id: task_id_clone,
                            conversation_id: conv_id_clone.clone(),
                            message: assistant_msg,
                        },
                    );

                    if is_first_turn && !prompt_for_title.trim().is_empty() {
                        let app_title = app_clone.clone();
                        let storage_title = Arc::clone(&storage);
                        let provider_title = provider.clone();
                        let conv_title_id = conv_id_clone.clone();
                        let locale_title = resolved_locale.clone();
                        let prompt_excerpt: String = prompt_for_title.chars().take(360).collect();
                        let reply_excerpt: String = outcome.text.chars().take(480).collect();
                        tauri::async_runtime::spawn(async move {
                            let title_prompt = format!(
                                "Generate a concise 2 to 5 word chat title in the user's language ({locale_title}) summarizing this conversation. Return ONLY the plain title with no quotes, markdown, or trailing punctuation.\n\nUser: {prompt_excerpt}\nAssistant: {reply_excerpt}"
                            );
                            if let Some(raw_title) = crate::voice::generate_fast_summary(
                                &app_title,
                                Some(&provider_title),
                                &title_prompt,
                                &locale_title,
                            )
                            .await
                            {
                                let cleaned = raw_title
                                    .trim()
                                    .trim_matches(|c| c == '"' || c == '\'' || c == '.' || c == ':')
                                    .chars()
                                    .take(56)
                                    .collect::<String>();
                                let cleaned_trimmed = cleaned.trim();
                                if !cleaned_trimmed.is_empty()
                                    && storage_title
                                        .rename_conversation(&conv_title_id, cleaned_trimmed)
                                        .is_ok()
                                {
                                    let _ = app_title.emit("avi://conversations-updated", ());
                                }
                            }
                        });
                    }

                    let in_speech_mode = app_clone
                        .try_state::<AppState>()
                        .map(|s| s.speech_mode.load(std::sync::atomic::Ordering::Relaxed))
                        .unwrap_or(false);
                    if (settings.voice.spoken_responses || in_speech_mode)
                        && !outcome.text.trim().is_empty()
                    {
                        orchestrator.set_state(&app_clone, AppStateKind::Thinking, None);
                        let spoken = crate::voice::prepare_speech_summary(
                            &app_clone,
                            Some(&provider),
                            &outcome.text,
                            &resolved_locale,
                        )
                        .await;
                        orchestrator.set_state(&app_clone, AppStateKind::Completed, None);
                        if !spoken.trim().is_empty() {
                            let _ =
                                crate::voice::speak_natural(&app_clone, &spoken, &settings.voice)
                                    .await;
                        }
                    } else {
                        orchestrator.set_state(&app_clone, AppStateKind::Completed, None);
                    }

                    if let Some(app_state) = app_clone.try_state::<AppState>() {
                        if app_state
                            .speech_mode
                            .load(std::sync::atomic::Ordering::Relaxed)
                        {
                            for _ in 0..160 {
                                if !app_state
                                    .speech_mode
                                    .load(std::sync::atomic::Ordering::Relaxed)
                                    || !crate::voice::is_any_speaking()
                                {
                                    break;
                                }
                                tokio::time::sleep(tokio::time::Duration::from_millis(120)).await;
                            }
                            tokio::time::sleep(tokio::time::Duration::from_millis(280)).await;
                            if app_state
                                .speech_mode
                                .load(std::sync::atomic::Ordering::Relaxed)
                                && !app_state.voice_recorder.is_listening()
                            {
                                let lang = platform::resolve_locale(&settings.voice.language);
                                let _ =
                                    app_state
                                        .voice_recorder
                                        .start(app_clone.clone(), lang, true);
                                return;
                            }
                        }
                    }

                    reset_idle_after(1800, &active_tasks, &orchestrator, &app_clone).await;
                    break;
                }
                Err(AviError::Cancelled) => {
                    let redirect_text = pending_steers
                        .iter()
                        .filter(|d| d.mode == SteerMode::Redirect || d.mode == SteerMode::Inject)
                        .map(|d| d.text.trim())
                        .filter(|t| !t.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n\n");

                    if !redirect_text.is_empty() {
                        let steer_user_msg = ChatMessage {
                            id: Uuid::new_v4().to_string(),
                            conversation_id: conv_id_clone.clone(),
                            role: MessageRole::User,
                            content: redirect_text.clone(),
                            thinking: None,
                            provider_id: Some(provider.id.clone()),
                            model_id: model_id.clone(),
                            tools: Vec::new(),
                            attachments: Vec::new(),
                            usage: None,
                            created_at: Utc::now().to_rfc3339(),
                        };
                        let _ = storage.append_message(&steer_user_msg);
                        current_history = storage
                            .get_messages(&conv_id_clone)
                            .unwrap_or(current_history);
                        current_prompt = redirect_text.clone();
                        current_assistant_msg_id = Uuid::new_v4().to_string();
                        current_cancel_token = CancellationToken::new();
                        if let Ok(mut tasks) = active_tasks.lock() {
                            if let Some(handle) = tasks.get_mut(&task_id_clone) {
                                handle.cancel_token = current_cancel_token.clone();
                            }
                        }
                        let _ = app_clone.emit(
                            "avi://stream",
                            StreamEvent::SteerApplied {
                                task_id: task_id_clone.clone(),
                                conversation_id: conv_id_clone.clone(),
                                mode: SteerMode::Redirect,
                                text: redirect_text,
                            },
                        );
                        orchestrator.set_state(
                            &app_clone,
                            AppStateKind::Thinking,
                            Some("Redirecting...".to_string()),
                        );
                        continue;
                    }

                    if let Ok(mut tasks) = active_tasks.lock() {
                        tasks.remove(&task_id_clone);
                    }
                    crate::voice::stop_all_speech();
                    let _ = app_clone.emit(
                        "avi://stream",
                        StreamEvent::Cancelled {
                            task_id: task_id_clone,
                            conversation_id: conv_id_clone,
                        },
                    );
                    orchestrator.set_state(&app_clone, AppStateKind::Idle, None);
                    break;
                }
                Err(err) => {
                    if let Ok(mut tasks) = active_tasks.lock() {
                        tasks.remove(&task_id_clone);
                    }
                    let raw_msg = err.to_string();
                    let secret_key = format!("provider:{}", provider.id);
                    let secret_val = crate::secrets::SecretStore::get_secret(&secret_key)
                        .ok()
                        .flatten();
                    let msg = match secret_val.as_deref() {
                        Some(secret) => {
                            crate::secrets::SecretStore::redact_secrets(&raw_msg, &[secret])
                        }
                        None => raw_msg,
                    };
                    let _ = storage.record_audit("error", &msg, Some(&provider.name));
                    let _ = app_clone.emit(
                        "avi://stream",
                        StreamEvent::Error {
                            task_id: task_id_clone,
                            conversation_id: conv_id_clone,
                            error: msg,
                        },
                    );
                    orchestrator.set_state(&app_clone, AppStateKind::Error, None);
                    reset_idle_after(2400, &active_tasks, &orchestrator, &app_clone).await;
                    break;
                }
            }
        }
    });

    Ok(task_info)
}

async fn reset_idle_after(
    delay_ms: u64,
    active_tasks: &Arc<Mutex<HashMap<String, ActiveTaskHandle>>>,
    orchestrator: &Arc<Orchestrator>,
    app: &AppHandle,
) {
    tokio::time::sleep(tokio::time::Duration::from_millis(delay_ms)).await;
    let is_idle = active_tasks.lock().map(|t| t.is_empty()).unwrap_or(true);
    if is_idle {
        orchestrator.set_state(app, AppStateKind::Idle, None);
    }
}
