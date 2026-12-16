use crate::error::{AviError, AviResult};
use crate::models::{
    AppStateKind, AttachmentKind, MessageRole, ModelInfo, ProviderCapabilities, ProviderConfig,
    ProviderHealth, ProviderKind, StreamEvent, TurnUsage,
};
use crate::providers::http_shared::{
    build_client, build_headers, ensure_success, load_api_key, probe_api_provider, stream_sse,
    trim_base_url,
};
use crate::providers::{
    compose_prompt_with_text_attachments, AiConnector, ExecutionContext, TurnOutcome,
};
use async_trait::async_trait;
use reqwest::header::{HeaderValue, AUTHORIZATION};
use serde_json::{json, Value};

#[derive(Default)]
pub struct OpenAiCompatConnector;

impl OpenAiCompatConnector {
    pub fn new() -> Self {
        Self
    }

    fn base_url(config: &ProviderConfig) -> String {
        match config.kind {
            ProviderKind::Ollama => {
                let base = trim_base_url(config.base_url.as_deref(), "http://127.0.0.1:11434");
                if base.ends_with("/v1") {
                    base
                } else {
                    format!("{base}/v1")
                }
            }
            _ => trim_base_url(config.base_url.as_deref(), "https://api.openai.com/v1"),
        }
    }

    fn ollama_root(config: &ProviderConfig) -> String {
        let base = trim_base_url(config.base_url.as_deref(), "http://127.0.0.1:11434");
        base.strip_suffix("/v1").unwrap_or(&base).to_string()
    }
}

#[async_trait]
impl AiConnector for OpenAiCompatConnector {
    fn capabilities(&self, _config: &ProviderConfig) -> ProviderCapabilities {
        ProviderCapabilities {
            streaming: true,
            vision: true,
            tools: true,
            sessions: false,
            model_discovery: true,
            permissions: false,
            working_directory: false,
        }
    }

    async fn probe(&self, config: &ProviderConfig) -> AviResult<ProviderHealth> {
        probe_api_provider(
            self,
            config,
            "API key not configured in OS keychain",
            Self::base_url(config),
        )
        .await
    }

    async fn discover_models(&self, config: &ProviderConfig) -> AviResult<Vec<ModelInfo>> {
        let client = build_client()?;
        let mut headers = build_headers(config)?;
        if let Some(key) = load_api_key(config)? {
            headers.insert(
                AUTHORIZATION,
                HeaderValue::from_str(&format!("Bearer {key}"))
                    .map_err(|e| AviError::Provider(format!("Invalid API key format: {e}")))?,
            );
        } else if config.requires_api_key {
            return Err(AviError::AuthRequired("Missing API key".to_string()));
        }

        if config.kind == ProviderKind::Ollama {
            let tags_url = format!("{}/api/tags", Self::ollama_root(config));
            if let Ok(resp) = client.get(&tags_url).headers(headers.clone()).send().await {
                if resp.status().is_success() {
                    let body: Value = resp.json().await?;
                    let models = body
                        .get("models")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|m| {
                                    let id = m.get("name")?.as_str()?.to_string();
                                    Some(ModelInfo {
                                        name: id.clone(),
                                        id,
                                        context_window: None,
                                        supports_vision: true,
                                        supports_tools: true,
                                    })
                                })
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    if !models.is_empty() {
                        return Ok(models);
                    }
                }
            }
        }

        let url = format!("{}/models", Self::base_url(config));
        let resp = ensure_success(client.get(url).headers(headers).send().await?).await?;
        let body: Value = resp.json().await?;
        let mut models: Vec<ModelInfo> = body
            .get("data")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        let id = m.get("id")?.as_str()?.to_string();
                        Some(ModelInfo {
                            name: id.clone(),
                            id,
                            context_window: None,
                            supports_vision: true,
                            supports_tools: true,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        models.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(models)
    }

    async fn run_turn(
        &self,
        config: &ProviderConfig,
        ctx: ExecutionContext,
    ) -> AviResult<TurnOutcome> {
        let model = ctx
            .model_id
            .clone()
            .or_else(|| config.default_model.clone())
            .or_else(|| crate::providers::pick_preferred_default_model(config.kind, &config.models))
            .ok_or_else(|| {
                AviError::Provider(format!(
                    "No model selected for {}. Fetch models in Settings first.",
                    config.name
                ))
            })?;

        let client = build_client()?;
        let mut headers = build_headers(config)?;
        if let Some(key) = load_api_key(config)? {
            headers.insert(
                AUTHORIZATION,
                HeaderValue::from_str(&format!("Bearer {key}"))
                    .map_err(|e| AviError::Provider(format!("Invalid API key format: {e}")))?,
            );
        } else if config.requires_api_key {
            return Err(AviError::AuthRequired(format!(
                "API key missing for {}",
                config.name
            )));
        }

        let mut messages: Vec<Value> = ctx
            .history
            .iter()
            .take(ctx.history.len().saturating_sub(1))
            .map(|m| {
                let role = match m.role {
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                    MessageRole::System => "system",
                };
                json!({ "role": role, "content": m.content })
            })
            .collect();

        if ctx.app_handle.is_some() {
            messages.insert(
                0,
                json!({ "role": "system", "content": crate::providers::build_global_system_prompt(&ctx, config) }),
            );
        }

        let prompt_text = compose_prompt_with_text_attachments(&ctx.prompt, &ctx.attachments);
        let images: Vec<&crate::models::AttachmentInput> = ctx
            .attachments
            .iter()
            .filter(|a| {
                matches!(
                    a.kind,
                    AttachmentKind::ScreenCapture | AttachmentKind::AnnotatedScreen
                ) && a.image_base64.is_some()
            })
            .collect();

        if images.is_empty() {
            messages.push(json!({ "role": "user", "content": prompt_text }));
        } else {
            let mut parts = vec![json!({ "type": "text", "text": prompt_text })];
            for img in images {
                if let Some(b64) = &img.image_base64 {
                    let mime = img.mime_type.as_deref().unwrap_or("image/png");
                    parts.push(json!({
                        "type": "image_url",
                        "image_url": { "url": format!("data:{mime};base64,{b64}") }
                    }));
                }
            }
            messages.push(json!({ "role": "user", "content": parts }));
        }

        ctx.emit(StreamEvent::StateChanged {
            task_id: ctx.task_id.clone(),
            state: AppStateKind::Thinking,
            label: Some(format!("Querying {model}")),
        });

        let url = format!("{}/chat/completions", Self::base_url(config));
        let mut full_text = String::new();
        let mut full_thinking = String::new();
        let mut recorded_tools = Vec::new();
        let mut usage: Option<TurnUsage> = None;
        let mut use_tools = ctx.app_handle.is_some()
            && ctx
                .mcp_servers
                .iter()
                .any(|m| m.enabled && m.id == "avi-desktop");
        let mut include_stream_options = true;

        for round in 0..6 {
            let mut payload = json!({
                "model": model,
                "messages": messages,
                "stream": true
            });
            if include_stream_options {
                payload["stream_options"] = json!({ "include_usage": true });
            }
            if use_tools {
                payload["tools"] = Value::Array(crate::desktop_mcp::openai_tools_json());
            }

            let raw_resp = client
                .post(&url)
                .headers(headers.clone())
                .json(&payload)
                .send()
                .await?;

            if round == 0 && raw_resp.status().as_u16() == 400 {
                if use_tools {
                    use_tools = false;
                    continue;
                }
                if include_stream_options {
                    include_stream_options = false;
                    continue;
                }
            }
            let resp = ensure_success(raw_resp).await?;

            let mut round_text = String::new();
            let mut pending_calls: Vec<(String, String, String)> = Vec::new();

            stream_sse(resp, &ctx.cancel_token, |data| {
                let Ok(chunk) = serde_json::from_str::<Value>(data) else {
                    return Ok(());
                };
                if let Some(delta_text) = chunk
                    .pointer("/choices/0/delta/content")
                    .and_then(Value::as_str)
                {
                    if !delta_text.is_empty() {
                        round_text.push_str(delta_text);
                        full_text.push_str(delta_text);
                        ctx.emit(StreamEvent::StateChanged {
                            task_id: ctx.task_id.clone(),
                            state: AppStateKind::Executing,
                            label: Some("Streaming".to_string()),
                        });
                        ctx.emit(StreamEvent::TextDelta {
                            task_id: ctx.task_id.clone(),
                            delta: delta_text.to_string(),
                        });
                    }
                }
                if let Some(tc_arr) = chunk
                    .pointer("/choices/0/delta/tool_calls")
                    .and_then(Value::as_array)
                {
                    for tc in tc_arr {
                        let idx = tc.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                        while pending_calls.len() <= idx {
                            pending_calls.push((String::new(), String::new(), String::new()));
                        }
                        if let Some(id) = tc.get("id").and_then(Value::as_str) {
                            pending_calls[idx].0 = id.to_string();
                        }
                        if let Some(name) = tc.pointer("/function/name").and_then(Value::as_str) {
                            pending_calls[idx].1.push_str(name);
                        }
                        if let Some(arg_chunk) =
                            tc.pointer("/function/arguments").and_then(Value::as_str)
                        {
                            pending_calls[idx].2.push_str(arg_chunk);
                        }
                    }
                }
                if let Some(reasoning) = chunk
                    .pointer("/choices/0/delta/reasoning_content")
                    .and_then(Value::as_str)
                {
                    if !reasoning.is_empty() {
                        full_thinking.push_str(reasoning);
                        ctx.emit(StreamEvent::ThoughtDelta {
                            task_id: ctx.task_id.clone(),
                            delta: reasoning.to_string(),
                        });
                    }
                }
                if let Some(u) = chunk.get("usage").filter(|v| !v.is_null()) {
                    let parsed = TurnUsage {
                        input_tokens: u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0),
                        output_tokens: u
                            .get("completion_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        total_tokens: u.get("total_tokens").and_then(Value::as_u64).unwrap_or(0),
                        context_used: None,
                        context_limit: None,
                    };
                    usage = Some(parsed.clone());
                    ctx.emit(StreamEvent::Usage {
                        task_id: ctx.task_id.clone(),
                        usage: parsed,
                    });
                }
                Ok(())
            })
            .await?;

            if pending_calls.is_empty() {
                break;
            }

            let assistant_tool_calls: Vec<Value> = pending_calls
                .iter()
                .enumerate()
                .map(|(idx, (id, name, args_str))| {
                    let call_id = if id.is_empty() {
                        format!("call_{round}_{idx}")
                    } else {
                        id.clone()
                    };
                    json!({
                        "id": call_id,
                        "type": "function",
                        "function": { "name": name, "arguments": args_str }
                    })
                })
                .collect();

            messages.push(json!({
                "role": "assistant",
                "content": if round_text.is_empty() { Value::Null } else { Value::String(round_text) },
                "tool_calls": assistant_tool_calls
            }));

            for (idx, (id, name, args_str)) in pending_calls.into_iter().enumerate() {
                let call_id = if id.is_empty() {
                    format!("call_{round}_{idx}")
                } else {
                    id
                };
                let args_val: Value = serde_json::from_str(&args_str).unwrap_or_else(|_| json!({}));
                let result_str = crate::desktop_mcp::invoke_tool_with_events(
                    &ctx,
                    &call_id,
                    &name,
                    &args_val,
                    &mut recorded_tools,
                )
                .await;
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "content": result_str
                }));
            }
        }

        Ok(TurnOutcome {
            text: full_text,
            thinking: if full_thinking.is_empty() {
                None
            } else {
                Some(full_thinking)
            },
            tools: recorded_tools,
            usage,
            external_session_id: None,
        })
    }
}
