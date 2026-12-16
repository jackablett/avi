use crate::error::{AviError, AviResult};
use crate::models::{
    ActiveTaskInfo, AnnotationKind, AppSettings, AppStateKind, AttachmentInput, AttachmentKind,
    AuditLogEntry, CanvasAnnotation, CanvasSnapshot, ChatMessage, ConversationSummary,
    DesktopWindowInfo, DisplayInfo, McpServerConfig, McpToolInfo, ModelInfo, OrbSnapshot,
    PermissionAuditStatus, ProviderConfig, ProviderHealth, ProviderView, RunPromptRequest,
    SteerAck, SteerDirective,
};
use crate::orchestrator::Orchestrator;
use crate::platform::{self, ORB_WINDOW_SIZE, QUICK_CHAT_WINDOW_HEIGHT, QUICK_CHAT_WINDOW_WIDTH};
use crate::providers::mcp::discover_mcp_tools;
use crate::providers::{ConnectorRegistry, PermissionBroker};
use crate::runner::{self, ActiveTaskHandle};
use crate::secrets::SecretStore;
use crate::storage::Storage;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{menu::CheckMenuItem, AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use uuid::Uuid;

pub struct AppState {
    pub storage: Arc<Storage>,
    pub registry: Arc<ConnectorRegistry>,
    pub orchestrator: Arc<Orchestrator>,
    pub permission_broker: Arc<PermissionBroker>,
    pub active_tasks: Arc<Mutex<HashMap<String, ActiveTaskHandle>>>,
    pub speech_mode: Arc<AtomicBool>,
    pub speech_menu_item: Mutex<Option<CheckMenuItem<Wry>>>,
    pub voice_recorder: Arc<crate::voice::VoiceRecorderState>,
    pub desktop_mcp_url: Arc<Mutex<Option<String>>>,
    pub pending_update: Mutex<Option<crate::models::AppUpdateInfo>>,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AviResult<AppSettings> {
    state.storage.load_settings()
}

pub fn apply_and_save_settings(
    app: &AppHandle,
    state: &AppState,
    settings: AppSettings,
) -> AviResult<AppSettings> {
    let previous = state.storage.load_settings()?;
    state.storage.save_settings(&settings)?;
    state.orchestrator.update_settings(app, settings.clone());

    if previous.theme != settings.theme {
        let app_clone = app.clone();
        let next_theme = settings.theme;
        let _ = app.run_on_main_thread(move || {
            platform::apply_window_theme(&app_clone, next_theme);
        });
    }

    if previous.show_dock_icon != settings.show_dock_icon {
        let app_clone = app.clone();
        let show = settings.show_dock_icon;
        let _ = app.run_on_main_thread(move || {
            platform::set_dock_visibility(&app_clone, show);
        });
    }

    if previous.launch_at_login != settings.launch_at_login {
        platform::set_launch_at_login(settings.launch_at_login)?;
    }

    if previous.shortcuts.toggle_command != settings.shortcuts.toggle_command
        || previous.shortcuts.toggle_annotate != settings.shortcuts.toggle_annotate
        || previous.shortcuts.toggle_orb != settings.shortcuts.toggle_orb
        || previous.shortcuts.toggle_speech != settings.shortcuts.toggle_speech
        || previous.shortcuts.toggle_quick_chat != settings.shortcuts.toggle_quick_chat
    {
        register_shortcuts(app, &settings)?;
    }

    let _ = app.emit("avi://settings-updated", &settings);
    Ok(settings)
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> AviResult<AppSettings> {
    apply_and_save_settings(&app, &state, settings)
}

#[tauri::command]
pub fn get_app_update_state(
    app: AppHandle,
    state: State<'_, AppState>,
) -> crate::models::AppUpdateInfo {
    if let Ok(guard) = state.pending_update.lock() {
        if let Some(info) = guard.as_ref() {
            return info.clone();
        }
    }
    let settings = state.storage.load_settings().unwrap_or_default();
    crate::updater::base_update_info(&app, &settings, "idle", None)
}

#[tauri::command]
pub async fn check_app_updates(
    app: AppHandle,
    state: State<'_, AppState>,
    respect_skipped: Option<bool>,
) -> AviResult<crate::models::AppUpdateInfo> {
    let settings = state.storage.load_settings()?;
    let info =
        crate::updater::check_for_updates(&app, &settings, respect_skipped.unwrap_or(false)).await;
    if let Ok(mut guard) = state.pending_update.lock() {
        *guard = Some(info.clone());
    }
    if info.update_available {
        let _ = app.emit("avi://update-available", &info);
    }
    Ok(info)
}

#[tauri::command]
pub async fn install_app_update(app: AppHandle, state: State<'_, AppState>) -> AviResult<String> {
    let settings = state.storage.load_settings()?;
    crate::updater::install_update(&app, &settings).await
}

#[tauri::command]
pub async fn list_providers(state: State<'_, AppState>) -> AviResult<Vec<ProviderView>> {
    let storage = Arc::clone(&state.storage);
    let configs = tauri::async_runtime::spawn_blocking(move || storage.list_providers())
        .await
        .map_err(|e| AviError::Message(format!("Task join error: {e}")))??;
    let futures = configs.into_iter().map(|cfg| {
        let registry = Arc::clone(&state.registry);
        async move {
            let connector = registry.connector_for(cfg.kind);
            let capabilities = connector.capabilities(&cfg);
            let secret_key = format!("provider:{}", cfg.id);
            let has_secret =
                tauri::async_runtime::spawn_blocking(move || SecretStore::has_secret(&secret_key))
                    .await
                    .unwrap_or(false);
            let status = if !cfg.enabled {
                ProviderHealth {
                    level: crate::models::HealthLevel::Disabled,
                    message: "Disabled".to_string(),
                    version: None,
                    resolved_path: None,
                    auth_methods: Vec::new(),
                }
            } else {
                connector
                    .probe(&cfg)
                    .await
                    .unwrap_or_else(|e| ProviderHealth {
                        level: crate::models::HealthLevel::Unavailable,
                        message: e.to_string(),
                        version: None,
                        resolved_path: None,
                        auth_methods: Vec::new(),
                    })
            };
            ProviderView {
                config: cfg,
                capabilities,
                has_secret,
                status,
            }
        }
    });
    Ok(futures_util::future::join_all(futures).await)
}

#[tauri::command]
pub async fn save_provider(
    app: AppHandle,
    state: State<'_, AppState>,
    mut config: ProviderConfig,
    api_key: Option<String>,
) -> AviResult<ProviderView> {
    let now = Utc::now().to_rfc3339();
    if config.id.trim().is_empty() {
        config.id = format!(
            "{}-{}",
            serde_json::to_string(&config.kind)
                .unwrap_or_else(|_| "provider".to_string())
                .trim_matches('"'),
            &Uuid::new_v4().to_string()[..8]
        );
    }
    if config.created_at.is_empty() {
        config.created_at = now.clone();
    }
    config.updated_at = now;

    if let Some(key) = api_key {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            config.enabled = true;
            SecretStore::set_secret(&format!("provider:{}", config.id), trimmed)?;
            let _ = state.storage.record_audit(
                "secret",
                &format!("Updated credential for {}", config.name),
                None,
            );
        }
    }

    state.storage.upsert_provider(&config)?;
    let connector = state.registry.connector_for(config.kind);
    let capabilities = connector.capabilities(&config);
    let has_secret = SecretStore::has_secret(&format!("provider:{}", config.id));
    let status = connector.probe(&config).await?;
    let view = ProviderView {
        config,
        capabilities,
        has_secret,
        status,
    };
    let _ = app.emit("avi://providers-updated", ());
    Ok(view)
}

#[tauri::command]
pub fn delete_provider(
    app: AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
) -> AviResult<()> {
    let _ = SecretStore::delete_secret(&format!("provider:{provider_id}"));
    state.storage.delete_provider(&provider_id)?;
    let _ = app.emit("avi://providers-updated", ());
    Ok(())
}

#[tauri::command]
pub fn clear_provider_secret(
    app: AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
) -> AviResult<()> {
    SecretStore::delete_secret(&format!("provider:{provider_id}"))?;
    let _ = state.storage.record_audit(
        "secret",
        &format!("Removed credential for {provider_id}"),
        None,
    );
    let _ = app.emit("avi://providers-updated", ());
    Ok(())
}

#[tauri::command]
pub async fn probe_provider(
    state: State<'_, AppState>,
    provider_id: String,
) -> AviResult<ProviderHealth> {
    let config = state
        .storage
        .get_provider(&provider_id)?
        .ok_or_else(|| AviError::NotFound(format!("Provider {provider_id}")))?;
    let connector = state.registry.connector_for(config.kind);
    connector.probe(&config).await
}

#[tauri::command]
pub async fn discover_provider_models(
    app: AppHandle,
    state: State<'_, AppState>,
    provider_id: String,
) -> AviResult<Vec<ModelInfo>> {
    let mut config = state
        .storage
        .get_provider(&provider_id)?
        .ok_or_else(|| AviError::NotFound(format!("Provider {provider_id}")))?;
    let connector = state.registry.connector_for(config.kind);
    let models = connector.discover_models(&config).await?;
    config.models = models.clone();
    let default_valid = config
        .default_model
        .as_ref()
        .is_some_and(|d| models.iter().any(|m| &m.id == d));
    if !default_valid {
        config.default_model = crate::providers::pick_preferred_default_model(config.kind, &models);
    }
    config.updated_at = Utc::now().to_rfc3339();
    state.storage.upsert_provider(&config)?;

    if let Ok(mut settings) = state.storage.load_settings() {
        if settings.active_provider_id == config.id && settings.active_model_id.is_none() {
            settings.active_model_id = config.default_model.clone();
            let _ = state.storage.save_settings(&settings);
            let _ = app.emit("avi://settings-updated", &settings);
        }
    }

    let _ = app.emit("avi://providers-updated", ());
    Ok(models)
}

#[tauri::command]
pub async fn list_conversations(state: State<'_, AppState>) -> AviResult<Vec<ConversationSummary>> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || storage.list_conversations(100))
        .await
        .map_err(|e| AviError::Message(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn search_conversations(
    state: State<'_, AppState>,
    query: String,
) -> AviResult<Vec<ConversationSummary>> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || storage.search_conversations(&query, 100))
        .await
        .map_err(|e| AviError::Message(format!("Task join error: {e}")))?
}

#[tauri::command]
pub fn rename_conversation(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: String,
    title: String,
) -> AviResult<()> {
    state
        .storage
        .rename_conversation(&conversation_id, &title)?;
    let _ = app.emit("avi://conversations-updated", ());
    Ok(())
}

#[tauri::command]
pub async fn get_conversation_messages(
    state: State<'_, AppState>,
    conversation_id: String,
) -> AviResult<Vec<ChatMessage>> {
    let storage = Arc::clone(&state.storage);
    tauri::async_runtime::spawn_blocking(move || storage.get_messages(&conversation_id))
        .await
        .map_err(|e| AviError::Message(format!("Task join error: {e}")))?
}

#[tauri::command]
pub fn delete_conversation(
    app: AppHandle,
    state: State<'_, AppState>,
    conversation_id: String,
) -> AviResult<()> {
    state.storage.delete_conversation(&conversation_id)?;
    if let Ok(mut settings) = state.storage.load_settings() {
        if settings.last_conversation_id.as_deref() == Some(conversation_id.as_str()) {
            settings.last_conversation_id = None;
            let _ = state.storage.save_settings(&settings);
            let _ = app.emit("avi://settings-updated", &settings);
        }
    }
    let _ = app.emit("avi://conversations-updated", ());
    Ok(())
}

#[tauri::command]
pub fn clear_all_conversations(app: AppHandle, state: State<'_, AppState>) -> AviResult<()> {
    state.storage.clear_all_conversations()?;
    state.voice_recorder.clear_conversation();
    if let Ok(mut settings) = state.storage.load_settings() {
        if settings.last_conversation_id.is_some() {
            settings.last_conversation_id = None;
            let _ = state.storage.save_settings(&settings);
            let _ = app.emit("avi://settings-updated", &settings);
        }
    }
    let _ = app.emit("avi://conversations-updated", ());
    Ok(())
}

#[tauri::command]
pub fn list_mcp_servers(state: State<'_, AppState>) -> AviResult<Vec<McpServerConfig>> {
    state.storage.list_mcp_servers()
}

#[tauri::command]
pub async fn save_mcp_server(
    app: AppHandle,
    state: State<'_, AppState>,
    mut server: McpServerConfig,
) -> AviResult<McpServerConfig> {
    if server.id.trim().is_empty() {
        server.id = format!("mcp-{}", &Uuid::new_v4().to_string()[..8]);
    }
    let transport_str = match server.transport {
        crate::models::McpTransport::Stdio => "stdio",
        crate::models::McpTransport::Http => "http",
    };
    let verdict = crate::safety::check_mcp_server(
        &server.name,
        transport_str,
        server.command.as_deref(),
        &server.args,
        server.url.as_deref(),
    );
    if verdict.level == crate::safety::TrustLevel::Block {
        return Err(AviError::PermissionDenied(verdict.reason));
    }
    server.updated_at = Utc::now().to_rfc3339();
    state.storage.upsert_mcp_server(&server)?;
    let _ = app.emit("avi://mcp-updated", ());
    Ok(server)
}

#[tauri::command]
pub async fn test_mcp_server(
    app: AppHandle,
    state: State<'_, AppState>,
    server_id: String,
) -> AviResult<Vec<McpToolInfo>> {
    let servers = state.storage.list_mcp_servers()?;
    let mut target = servers
        .into_iter()
        .find(|s| s.id == server_id)
        .ok_or_else(|| AviError::NotFound(format!("MCP server {server_id}")))?;
    let tools = discover_mcp_tools(&target).await?;
    target.tools = tools.clone();
    target.updated_at = Utc::now().to_rfc3339();
    state.storage.upsert_mcp_server(&target)?;
    let _ = app.emit("avi://mcp-updated", ());
    Ok(tools)
}

#[tauri::command]
pub fn delete_mcp_server(
    app: AppHandle,
    state: State<'_, AppState>,
    server_id: String,
) -> AviResult<()> {
    state.storage.delete_mcp_server(&server_id)?;
    let _ = app.emit("avi://mcp-updated", ());
    Ok(())
}

#[tauri::command]
pub async fn run_prompt(
    app: AppHandle,
    state: State<'_, AppState>,
    request: RunPromptRequest,
) -> AviResult<ActiveTaskInfo> {
    runner::execute_prompt_task(&app, &state, request).await
}

#[tauri::command]
pub fn cancel_task(state: State<'_, AppState>, task_id: String) -> AviResult<bool> {
    if let Ok(mut tasks) = state.active_tasks.lock() {
        if let Some(handle) = tasks.remove(&task_id) {
            handle.cancel_token.cancel();
            return Ok(true);
        }
    }
    Ok(false)
}

#[tauri::command]
pub fn steer_active_run(
    app: AppHandle,
    state: State<'_, AppState>,
    directive: SteerDirective,
) -> AviResult<SteerAck> {
    runner::steer_active_task(&app, &state, directive)
}

#[tauri::command]
pub fn resolve_permission(
    state: State<'_, AppState>,
    request_id: String,
    option_id: String,
) -> AviResult<bool> {
    let resolved = state
        .permission_broker
        .resolve(&request_id, option_id.clone());
    let _ = state.storage.record_audit(
        "approval",
        &format!("Permission {request_id}: {option_id}"),
        None,
    );
    Ok(resolved)
}

#[tauri::command]
pub fn list_active_tasks(state: State<'_, AppState>) -> Vec<ActiveTaskInfo> {
    state
        .active_tasks
        .lock()
        .map(|m| m.values().map(|h| h.info.clone()).collect())
        .unwrap_or_default()
}

#[tauri::command]
pub fn get_orb_snapshot(state: State<'_, AppState>) -> OrbSnapshot {
    state.orchestrator.orb_snapshot()
}

#[tauri::command]
pub fn get_canvas_snapshot(state: State<'_, AppState>) -> CanvasSnapshot {
    state.orchestrator.canvas_snapshot()
}

#[tauri::command]
pub fn toggle_orb(app: AppHandle, state: State<'_, AppState>) -> bool {
    state.orchestrator.toggle_orb_visible(&app)
}

#[tauri::command]
pub fn roam_orb(
    app: AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    duration_ms: Option<u64>,
    label: Option<String>,
) {
    state.orchestrator.roam_to(&app, x, y, duration_ms, label);
}

#[tauri::command]
pub fn return_orb(app: AppHandle, state: State<'_, AppState>) {
    state.orchestrator.return_to_cursor(&app);
}

#[tauri::command]
pub fn dock_orb(app: AppHandle, state: State<'_, AppState>, x: f64, y: f64) {
    state.orchestrator.dock_orb(&app, x, y);
}

#[tauri::command]
pub fn undock_orb(app: AppHandle, state: State<'_, AppState>) {
    state.orchestrator.undock_orb(&app);
}

#[tauri::command]
pub fn set_orb_state(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: AppStateKind,
    label: Option<String>,
) {
    state.orchestrator.set_state(&app, kind, label);
}

#[tauri::command]
pub fn set_canvas_interactive(app: AppHandle, state: State<'_, AppState>, interactive: bool) {
    state.orchestrator.set_canvas_interactive(&app, interactive);
}

#[tauri::command]
pub fn push_canvas_annotation(
    app: AppHandle,
    state: State<'_, AppState>,
    annotation: CanvasAnnotation,
) {
    state.orchestrator.push_annotation(&app, annotation);
}

#[tauri::command]
pub fn clear_canvas_annotations(app: AppHandle, state: State<'_, AppState>) {
    state.orchestrator.clear_annotations(&app);
}

#[tauri::command]
pub fn update_canvas_hit_rects(state: State<'_, AppState>, rects: Vec<crate::models::HitRect>) {
    state.orchestrator.update_canvas_hit_rects(rects);
}

#[tauri::command]
pub fn push_generative_card(
    app: AppHandle,
    state: State<'_, AppState>,
    card: crate::models::GenerativeCard,
) {
    state.orchestrator.push_generative_card(&app, card);
}

#[tauri::command]
pub fn update_generative_card(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    x: Option<f64>,
    y: Option<f64>,
    pinned: Option<bool>,
    expanded: Option<bool>,
) {
    state
        .orchestrator
        .update_generative_card(&app, &id, x, y, pinned, expanded);
}

#[tauri::command]
pub fn dismiss_generative_card(app: AppHandle, state: State<'_, AppState>, id: String) {
    state.orchestrator.dismiss_generative_card(&app, &id);
}

#[tauri::command]
pub async fn execute_ui_action(
    app: AppHandle,
    state: State<'_, AppState>,
    action: crate::models::GenerativeAction,
) -> AviResult<()> {
    match action.action_do.as_str() {
        "copy" => platform::write_clipboard_text(&action.value),
        "open" => {
            let verdict = crate::safety::check_link(&action.value);
            if verdict.level == crate::safety::TrustLevel::Block {
                return Err(AviError::PermissionDenied(verdict.reason));
            }
            #[cfg(target_os = "macos")]
            {
                crate::process::std_command("open")
                    .arg(&action.value)
                    .spawn()
                    .map_err(|e| AviError::Message(e.to_string()))?;
            }
            #[cfg(target_os = "windows")]
            {
                crate::process::std_command("explorer.exe")
                    .arg(&action.value)
                    .spawn()
                    .map_err(|e| AviError::Message(e.to_string()))?;
            }
            #[cfg(target_os = "linux")]
            {
                crate::process::std_command("xdg-open")
                    .arg(&action.value)
                    .spawn()
                    .map_err(|e| AviError::Message(e.to_string()))?;
            }
            Ok(())
        }
        "ask" => {
            let settings = state.storage.load_settings()?;
            let request = RunPromptRequest {
                conversation_id: None,
                prompt: action.value,
                provider_id: Some(settings.active_provider_id),
                model_id: settings.active_model_id,
                project_dir: settings.active_project_dir,
                execution_mode: Some(settings.execution_mode),
                attachments: Vec::new(),
            };
            let _ = runner::execute_prompt_task(&app, &state, request).await?;
            Ok(())
        }
        other => Err(AviError::Message(format!("Unsupported UI action: {other}"))),
    }
}

#[tauri::command]
pub fn annotate_desktop_window(
    app: AppHandle,
    state: State<'_, AppState>,
    owner_query: String,
    label: Option<String>,
) -> AviResult<Option<DesktopWindowInfo>> {
    let settings = state.storage.load_settings()?;
    if !settings.privacy.allow_window_orchestration {
        return Err(AviError::PermissionDenied(
            "Window orchestration is disabled in Privacy settings".to_string(),
        ));
    }
    let q = owner_query.to_lowercase();
    let windows = platform::list_windows();
    let matched = windows
        .into_iter()
        .find(|w| w.owner_name.to_lowercase().contains(&q) || w.title.to_lowercase().contains(&q));

    if let Some(ref win) = matched {
        state.orchestrator.push_annotation(
            &app,
            CanvasAnnotation {
                id: Uuid::new_v4().to_string(),
                kind: AnnotationKind::HighlightRect,
                x: win.x,
                y: win.y,
                width: Some(win.width),
                height: Some(win.height),
                to_x: None,
                to_y: None,
                points: Vec::new(),
                label: Some(label.unwrap_or_else(|| win.owner_name.clone())),
                step_number: None,
                color: "#0A84FF".to_string(),
                expires_at_ms: None,
            },
        );
        let _ = state.storage.record_audit(
            "orchestration",
            &format!("Highlighted window {}", win.owner_name),
            Some(&win.title),
        );
    }

    Ok(matched)
}

#[tauri::command]
pub fn list_desktop_windows(state: State<'_, AppState>) -> AviResult<Vec<DesktopWindowInfo>> {
    let settings = state.storage.load_settings()?;
    if !settings.privacy.allow_window_orchestration {
        return Ok(Vec::new());
    }
    Ok(platform::list_windows())
}

#[tauri::command]
pub fn list_displays(app: AppHandle) -> Vec<DisplayInfo> {
    platform::list_displays(&app)
}

#[tauri::command]
pub fn get_active_display(app: AppHandle) -> Option<DisplayInfo> {
    platform::active_display(&app)
}

#[tauri::command]
pub fn check_os_permissions() -> PermissionAuditStatus {
    platform::check_permissions()
}

#[tauri::command]
pub fn request_os_permission(kind: String) -> AviResult<bool> {
    platform::request_permission(&kind)
}

#[tauri::command]
pub fn open_privacy_settings(kind: String) -> AviResult<()> {
    platform::open_privacy_pane(&kind)
}

#[tauri::command]
pub fn capture_clipboard_context(state: State<'_, AppState>) -> AviResult<AttachmentInput> {
    let settings = state.storage.load_settings()?;
    if !settings.privacy.allow_clipboard_context {
        return Err(AviError::PermissionDenied(
            "Clipboard context is disabled in Privacy settings".to_string(),
        ));
    }
    let text = platform::read_clipboard_text()?;
    if text.trim().is_empty() {
        return Err(AviError::NotFound("Clipboard is empty".to_string()));
    }
    let _ = state.storage.record_audit(
        "context",
        "Attached clipboard text",
        Some(&format!("{} chars", text.len())),
    );
    Ok(AttachmentInput {
        kind: AttachmentKind::Clipboard,
        label: "Clipboard".to_string(),
        text_content: Some(text),
        image_base64: None,
        mime_type: Some("text/plain".to_string()),
    })
}

#[tauri::command]
pub fn copy_to_clipboard(text: String) -> AviResult<()> {
    platform::write_clipboard_text(&text)
}

#[tauri::command]
pub fn capture_screen_context(
    app: AppHandle,
    state: State<'_, AppState>,
    annotated: bool,
) -> AviResult<AttachmentInput> {
    let settings = state.storage.load_settings()?;
    if !settings.privacy.allow_screen_context {
        return Err(AviError::PermissionDenied(
            "Screen capture context is disabled in Privacy settings".to_string(),
        ));
    }
    let orb = state.orchestrator.orb_snapshot();
    let displays = platform::list_displays(&app);
    let active_display = platform::find_display_for_point(
        &displays,
        orb.orb_x + ORB_WINDOW_SIZE / 2.0,
        orb.orb_y + ORB_WINDOW_SIZE / 2.0,
    );
    let b64 = platform::capture_screen_png(active_display.as_ref())?;
    let kind = if annotated {
        AttachmentKind::AnnotatedScreen
    } else {
        AttachmentKind::ScreenCapture
    };
    let label = if annotated {
        "Annotated screen".to_string()
    } else {
        active_display
            .as_ref()
            .map(|d| format!("Screen ({})", d.name))
            .unwrap_or_else(|| "Screen capture".to_string())
    };
    let _ = state
        .storage
        .record_audit("context", &format!("Captured {label}"), None);
    Ok(AttachmentInput {
        kind,
        label,
        text_content: None,
        image_base64: Some(b64),
        mime_type: Some("image/png".to_string()),
    })
}

#[tauri::command]
pub async fn speak_response(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> AviResult<()> {
    let settings = state.storage.load_settings()?;
    let active_provider = state
        .storage
        .get_provider(&settings.active_provider_id)
        .ok()
        .flatten();
    let locale = platform::resolve_locale(&settings.voice.language);
    let spoken =
        crate::voice::prepare_speech_summary(&app, active_provider.as_ref(), &text, &locale).await;
    if spoken.trim().is_empty() {
        return Ok(());
    }
    crate::voice::speak_natural(&app, &spoken, &settings.voice).await
}

#[tauri::command]
pub fn stop_speaking() {
    crate::voice::stop_all_speech();
}

#[tauri::command]
pub fn list_system_voices(state: State<'_, AppState>, locale: Option<String>) -> Vec<String> {
    let resolved = locale
        .map(|l| platform::resolve_locale(&l))
        .unwrap_or_else(|| {
            state
                .storage
                .load_settings()
                .map(|s| platform::resolve_locale(&s.voice.language))
                .unwrap_or_else(|_| platform::detect_system_locale())
        });
    platform::list_voices(Some(&resolved))
}

pub fn apply_speech_mode(app: &AppHandle, state: &AppState, enabled: bool) -> bool {
    state.speech_mode.store(enabled, Ordering::Relaxed);
    if let Ok(guard) = state.speech_menu_item.lock() {
        if let Some(item) = guard.as_ref() {
            let _ = item.set_checked(enabled);
        }
    }
    if enabled {
        state
            .orchestrator
            .set_state(app, AppStateKind::Listening, Some("Listening".to_string()));
        let lang = state
            .storage
            .load_settings()
            .map(|s| platform::resolve_locale(&s.voice.language))
            .unwrap_or_else(|_| platform::detect_system_locale());
        if let Err(err) = state.voice_recorder.start(app.clone(), lang, true) {
            let _ = app.emit("avi://voice-error", err.to_string());
            state.speech_mode.store(false, Ordering::Relaxed);
            if let Ok(guard) = state.speech_menu_item.lock() {
                if let Some(item) = guard.as_ref() {
                    let _ = item.set_checked(false);
                }
            }
            state.orchestrator.set_state(app, AppStateKind::Idle, None);
            let _ = app.emit("avi://speech-mode", false);
            return false;
        }
    } else {
        state.voice_recorder.stop();
        platform::stop_speaking();
        state.orchestrator.set_state(app, AppStateKind::Idle, None);
    }
    let _ = app.emit("avi://speech-mode", enabled);
    enabled
}

#[tauri::command]
pub fn start_voice_capture(
    app: AppHandle,
    state: State<'_, AppState>,
    continuous: bool,
) -> AviResult<()> {
    let settings = state.storage.load_settings()?;
    if !settings.voice.input_enabled {
        return Err(AviError::PermissionDenied(
            "Voice input is disabled in Settings > Voice.".to_string(),
        ));
    }
    state
        .orchestrator
        .set_state(&app, AppStateKind::Listening, Some("Listening".to_string()));
    let lang = platform::resolve_locale(&settings.voice.language);
    state.voice_recorder.start(app, lang, continuous)
}

#[tauri::command]
pub fn stop_voice_capture(app: AppHandle, state: State<'_, AppState>) {
    state.voice_recorder.stop();
    state.orchestrator.set_state(&app, AppStateKind::Idle, None);
}

#[tauri::command]
pub fn get_speech_mode(state: State<'_, AppState>) -> bool {
    state.speech_mode.load(Ordering::Relaxed)
}

#[tauri::command]
pub fn set_speech_mode(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> bool {
    apply_speech_mode(&app, &state, enabled)
}

#[tauri::command]
pub async fn transcribe_audio_wav(
    state: State<'_, AppState>,
    wav_base64: String,
) -> AviResult<String> {
    crate::voice::transcribe_wav_cloud_or_cli(&state, &wav_base64).await
}

#[tauri::command]
pub fn list_audit_log(state: State<'_, AppState>) -> AviResult<Vec<AuditLogEntry>> {
    state.storage.list_audit_log(100)
}

#[tauri::command]
pub fn show_command_window(app: AppHandle) {
    toggle_command_window(&app, Some(true));
}

#[tauri::command]
pub fn complete_screen_annotation(app: AppHandle, state: State<'_, AppState>) -> AviResult<()> {
    let settings = state.storage.load_settings()?;
    if !settings.privacy.allow_screen_context {
        state.orchestrator.set_canvas_interactive(&app, false);
        return Err(AviError::PermissionDenied(
            "Screen capture context is disabled in Privacy settings".to_string(),
        ));
    }
    let orb = state.orchestrator.orb_snapshot();
    let displays = platform::list_displays(&app);
    let active_display = platform::find_display_for_point(
        &displays,
        orb.orb_x + ORB_WINDOW_SIZE / 2.0,
        orb.orb_y + ORB_WINDOW_SIZE / 2.0,
    );
    state.orchestrator.set_canvas_interactive(&app, false);
    let b64 = match platform::capture_screen_png(active_display.as_ref()) {
        Ok(data) => data,
        Err(err) => {
            toggle_command_window(&app, Some(true));
            let _ = app.emit("avi://notice", err.to_string());
            return Err(err);
        }
    };
    let attachment = AttachmentInput {
        kind: AttachmentKind::AnnotatedScreen,
        label: "Annotated screen".to_string(),
        text_content: None,
        image_base64: Some(b64),
        mime_type: Some("image/png".to_string()),
    };
    let _ = state
        .storage
        .record_audit("context", "Captured Annotated screen", None);
    toggle_command_window(&app, Some(true));
    let _ = app.emit("avi://annotated-screen", attachment);
    Ok(())
}

#[tauri::command]
pub fn hide_command_window(app: AppHandle) {
    toggle_command_window(&app, Some(false));
}

#[tauri::command]
pub fn toggle_quick_chat(app: AppHandle) -> bool {
    toggle_quick_chat_window(&app, None)
}

#[tauri::command]
pub fn show_quick_chat(app: AppHandle) -> bool {
    toggle_quick_chat_window(&app, Some(true))
}

#[tauri::command]
pub fn hide_quick_chat(app: AppHandle) -> bool {
    toggle_quick_chat_window(&app, Some(false))
}

#[tauri::command]
pub fn open_settings_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.set_always_on_top(true);
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

#[tauri::command]
pub fn open_onboarding_window(app: AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.orchestrator.hide_orb(&app);
    }
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_clone.get_webview_window("onboarding") {
            platform::configure_surface_window(&win);
            let _ = win.set_always_on_top(true);
            let _ = win.center();
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
        }
    });
}

#[tauri::command]
pub fn complete_onboarding(
    app: AppHandle,
    state: State<'_, AppState>,
    origin_x: Option<f64>,
    origin_y: Option<f64>,
) -> AviResult<AppSettings> {
    let fallback_origin = app.get_webview_window("onboarding").and_then(|win| {
        let pos = win.outer_position().ok()?;
        let size = win.outer_size().ok()?;
        let scale = win.scale_factor().ok().unwrap_or(1.0);
        Some((
            (pos.x as f64 + size.width as f64 / 2.0) / scale,
            (pos.y as f64 + size.height as f64 / 2.0) / scale,
        ))
    });
    let resolved_x = origin_x.or(fallback_origin.map(|p| p.0));
    let resolved_y = origin_y.or(fallback_origin.map(|p| p.1));

    let mut settings = state.storage.load_settings()?;
    settings.onboarding_completed = true;
    state.storage.save_settings(&settings)?;
    state.orchestrator.update_settings(&app, settings.clone());
    if settings.cursor_companion.enabled {
        state
            .orchestrator
            .launch_from_onboarding(&app, resolved_x, resolved_y);
    }
    if let Some(win) = app.get_webview_window("onboarding") {
        let _ = win.hide();
    }
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(tokio::time::Duration::from_millis(240)).await;
        toggle_command_window(&app_clone, Some(true));
    });
    let _ = app.emit("avi://settings-updated", &settings);
    Ok(settings)
}

#[tauri::command]
pub async fn reset_app(app: AppHandle, state: State<'_, AppState>) -> AviResult<()> {
    platform::stop_speaking();
    state.speech_mode.store(false, Ordering::Relaxed);
    if let Ok(guard) = state.speech_menu_item.lock() {
        if let Some(item) = guard.as_ref() {
            let _ = item.set_checked(false);
        }
    }

    if let Ok(mut tasks) = state.active_tasks.lock() {
        for (_, handle) in tasks.drain() {
            handle.cancel_token.cancel();
        }
    }

    state.voice_recorder.reset().await;

    if let Ok(providers) = state.storage.list_providers() {
        for cfg in providers {
            let _ = SecretStore::delete_secret(&format!("provider:{}", cfg.id));
        }
    }

    let defaults = state.storage.reset_all_data()?;
    if let Ok(mut guard) = state.pending_update.lock() {
        *guard = None;
    }
    let _ = platform::set_launch_at_login(defaults.launch_at_login);
    state.orchestrator.clear_annotations(&app);
    state.orchestrator.hide_orb(&app);
    state.orchestrator.update_settings(&app, defaults.clone());

    if let Some(cmd_win) = app.get_webview_window("command") {
        let _ = cmd_win.hide();
    }
    if let Some(quick_win) = app.get_webview_window("quick-chat") {
        let _ = quick_win.hide();
    }
    if let Some(settings_win) = app.get_webview_window("settings") {
        let _ = settings_win.hide();
    }
    let _ = app.emit("avi://settings-updated", &defaults);
    let _ = app.emit("avi://providers-updated", ());
    let _ = app.emit("avi://reset-completed", ());

    if cfg!(debug_assertions) {
        open_onboarding_window(app);
        return Ok(());
    }

    app.restart();
}

pub fn toggle_command_window(app: &AppHandle, force: Option<bool>) {
    let Some(cmd_win) = app.get_webview_window("command") else {
        return;
    };
    let currently_visible = cmd_win.is_visible().unwrap_or(false);
    let show = force.unwrap_or(!currently_visible);

    if !show {
        if let Some(state) = app.try_state::<AppState>() {
            state.orchestrator.undock_orb(app);
        }
    }

    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if show {
            platform::configure_command_window(&cmd_win);
            platform::position_window_on_active_monitor(&app_clone, &cmd_win);
            let _ = cmd_win.show();
            let _ = cmd_win.set_focus();
            let _ = app_clone.emit("avi://command-opened", ());
        } else {
            let _ = cmd_win.hide();
        }
    });
}

pub fn toggle_quick_chat_window(app: &AppHandle, force: Option<bool>) -> bool {
    let Some(quick_win) = app.get_webview_window("quick-chat") else {
        return false;
    };
    let currently_visible = quick_win.is_visible().unwrap_or(false);
    let show = force.unwrap_or(!currently_visible);

    let placement = if show {
        let (anchor_x, anchor_y) = app
            .try_state::<AppState>()
            .map(|state| {
                let orb = state.orchestrator.orb_snapshot();
                if orb.visible {
                    (
                        orb.orb_x + ORB_WINDOW_SIZE / 2.0,
                        orb.orb_y + ORB_WINDOW_SIZE / 2.0,
                    )
                } else {
                    platform::get_cursor_position().unwrap_or((400.0, 300.0))
                }
            })
            .unwrap_or_else(|| platform::get_cursor_position().unwrap_or((400.0, 300.0)));
        let displays = platform::list_displays(app);
        platform::find_display_for_point(&displays, anchor_x, anchor_y)
            .or_else(|| platform::active_display(app))
            .map(|disp| {
                platform::compute_quick_chat_placement(
                    anchor_x,
                    anchor_y,
                    QUICK_CHAT_WINDOW_WIDTH,
                    QUICK_CHAT_WINDOW_HEIGHT,
                    &disp,
                )
            })
    } else {
        None
    };

    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if show {
            let _ = quick_win.set_always_on_top(true);
            if let Some(ref p) = placement {
                platform::position_window_top_left(&quick_win, p.x, p.y);
            }
            let _ = quick_win.show();
            let _ = quick_win.set_focus();
            if let Some(ref p) = placement {
                let _ = app_clone.emit("avi://quick-chat-opened", p);
            }
        } else {
            let _ = quick_win.hide();
            let _ = app_clone.emit("avi://quick-chat-closed", ());
        }
    });

    show
}

pub fn normalize_shortcut_input(raw: &str) -> String {
    raw.split('+')
        .map(|part| {
            let trimmed = part.trim();
            match trimmed.to_ascii_lowercase().as_str() {
                "alt" | "option" | "opt" | "⌥" => "Alt".to_string(),
                "super" | "cmd" | "command" | "meta" | "win" | "windows" | "⌘" => {
                    "Super".to_string()
                }
                "control" | "ctrl" | "⌃" => "Control".to_string(),
                "shift" | "⇧" => "Shift".to_string(),
                "commandorcontrol" | "cmdorctrl" => "CommandOrControl".to_string(),
                "esc" => "Escape".to_string(),
                "return" => "Enter".to_string(),
                other if other.len() == 1 => other.to_ascii_uppercase(),
                _ => trimmed.to_string(),
            }
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("+")
}

pub fn register_shortcuts(app: &AppHandle, settings: &AppSettings) -> AviResult<()> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();

    let mut seen = Vec::new();
    for (raw, action) in [
        (settings.shortcuts.toggle_command.as_str(), "command"),
        (settings.shortcuts.toggle_annotate.as_str(), "annotate"),
        (settings.shortcuts.toggle_orb.as_str(), "orb"),
        (settings.shortcuts.toggle_speech.as_str(), "speech"),
        (settings.shortcuts.toggle_quick_chat.as_str(), "quick_chat"),
    ] {
        let normalized = normalize_shortcut_input(raw);
        if normalized.is_empty() || seen.contains(&normalized) {
            continue;
        }
        seen.push(normalized.clone());
        let Ok(shortcut) = normalized.parse::<Shortcut>() else {
            tracing::warn!("Invalid global shortcut string: {raw}");
            continue;
        };
        let action_owned = action.to_string();
        if let Err(err) = manager.on_shortcut(shortcut, move |app, _shortcut, event| {
            if event.state != tauri_plugin_global_shortcut::ShortcutState::Pressed {
                return;
            }
            match action_owned.as_str() {
                "command" => toggle_command_window(app, None),
                "annotate" => {
                    if let Some(state) = app.try_state::<AppState>() {
                        let current = state.orchestrator.canvas_snapshot().interactive;
                        state.orchestrator.set_canvas_interactive(app, !current);
                    }
                }
                "orb" => {
                    if let Some(state) = app.try_state::<AppState>() {
                        state.orchestrator.toggle_orb_visible(app);
                    }
                }
                "speech" => {
                    if let Some(state) = app.try_state::<AppState>() {
                        let next = !state.speech_mode.load(Ordering::Relaxed);
                        apply_speech_mode(app, &state, next);
                    }
                }
                "quick_chat" => {
                    toggle_quick_chat_window(app, None);
                }
                _ => {}
            }
        }) {
            tracing::warn!("Unable to register shortcut {normalized}: {err}");
        }
    }
    Ok(())
}
