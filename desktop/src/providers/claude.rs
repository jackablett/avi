use crate::error::{AviError, AviResult};
use crate::models::{
    AppStateKind, AttachmentKind, MessageRole, ModelInfo, ProviderCapabilities, ProviderConfig,
    ProviderHealth, StreamEvent, TurnUsage,
};
use crate::providers::http_shared::{
    build_client, build_headers, ensure_success, load_api_key, probe_api_provider, stream_sse,
    trim_base_url,
};
use crate::providers::{
    compose_prompt_with_text_attachments, AiConnector, ExecutionContext, TurnOutcome,
};
use async_trait::async_trait;
use reqwest::header::{HeaderName, HeaderValue};
use serde_json::{json, Value};

#[derive(Default)]
pub struct ClaudeConnector;

impl ClaudeConnector {
    pub fn new() -> Self {
        Self
    }

    fn base_url(config: &ProviderConfig) -> String {
        trim_base_url(config.base_url.as_deref(), "https://api.anthropic.com/v1")
    }

    fn auth_headers(
        config: &ProviderConfig,
        api_key: &str,
    ) -> AviResult<reqwest::header::HeaderMap> {
        let mut headers = build_headers(config)?;
        headers.insert(
            HeaderName::from_static("x-api-key"),
            HeaderValue::from_str(api_key)
                .map_err(|e| AviError::Provider(format!("Invalid Claude API key: {e}")))?,
        );
        headers.insert(
            HeaderName::from_static("anthropic-version"),
            HeaderValue::from_static("2023-06-01"),
        );
        Ok(headers)
    }
}

#[async_trait]
impl AiConnector for ClaudeConnector {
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
            "Anthropic API key not configured in OS keychain",
            Self::base_url(config),
        )
        .await
    }

    async fn discover_models(&self, config: &ProviderConfig) -> AviResult<Vec<ModelInfo>> {
        let key = load_api_key(config)?
            .ok_or_else(|| AviError::AuthRequired("Missing Anthropic API key".to_string()))?;
        let client = build_client()?;
        let headers = Self::auth_headers(config, &key)?;
        let url = format!("{}/models", Self::base_url(config));
        let resp = ensure_success(client.get(url).headers(headers).send().await?).await?;
        let body: Value = resp.json().await?;
        let models = body
            .get("data")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        let id = m.get("id")?.as_str()?.to_string();
                        let name = m
                            .get("display_name")
                            .and_then(Value::as_str)
                            .unwrap_or(&id)
                            .to_string();
                        Some(ModelInfo {
                            id,
                            name,
                            context_window: None,
                            supports_vision: true,
                            supports_tools: true,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(models)
    }

    async fn run_turn(
        &self,
        config: &ProviderConfig,
        ctx: ExecutionContext,
    ) -> AviResult<TurnOutcome> {
        let key = load_api_key(config)?
            .ok_or_else(|| AviError::AuthRequired("Missing Anthropic API key".to_string()))?;
        let model = ctx
            .model_id
            .clone()
            .or_else(|| config.default_model.clone())
            .or_else(|| crate::providers::pick_preferred_default_model(config.kind, &config.models))
            .ok_or_else(|| {
                AviError::Provider(
                    "No Claude model selected. Fetch models in Settings first.".to_string(),
                )
            })?;

        let client = build_client()?;
        let headers = Self::auth_headers(config, &key)?;

        let mut messages: Vec<Value> = ctx
            .history
            .iter()
            .take(ctx.history.len().saturating_sub(1))
            .filter(|m| m.role != MessageRole::System)
            .map(|m| {
                let role = match m.role {
                    MessageRole::Assistant => "assistant",
                    _ => "user",
                };
                json!({ "role": role, "content": m.content })
            })
            .collect();

        let prompt_text = compose_prompt_with_text_attachments(&ctx.prompt, &ctx.attachments);
        let mut content_blocks = Vec::new();
        for att in &ctx.attachments {
            if matches!(
                att.kind,
                AttachmentKind::ScreenCapture | AttachmentKind::AnnotatedScreen
            ) {
                if let Some(b64) = &att.image_base64 {
                    content_blocks.push(json!({
                        "type": "image",
                        "source": {
                            "type": "base64",
                            "media_type": att.mime_type.as_deref().unwrap_or("image/png"),
                            "data": b64
                        }
                    }));
                }
            }
        }
        content_blocks.push(json!({ "type": "text", "text": prompt_text }));
        messages.push(json!({ "role": "user", "content": content_blocks }));

        ctx.emit(StreamEvent::StateChanged {
            task_id: ctx.task_id.clone(),
            state: AppStateKind::Thinking,
            label: Some(format!("Querying {model}")),
        });

        let url = format!("{}/messages", Self::base_url(config));
        let mut full_text = String::new();
        let mut recorded_tools = Vec::new();
        let mut usage = TurnUsage {
            input_tokens: 0,
            output_tokens: 0,
            total_tokens: 0,
            context_used: None,
            context_limit: None,
        };

        for _round in 0..6 {
            let mut payload = json!({
                "model": model,
                "max_tokens": 4096,
                "stream": true,
                "messages": messages
            });
            if ctx.app_handle.is_some() {
                payload["system"] =
                    Value::String(crate::providers::build_global_system_prompt(&ctx, config));
                if ctx
                    .mcp_servers
                    .iter()
                    .any(|m| m.enabled && m.id == "avi-desktop")
                {
                    payload["tools"] = Value::Array(crate::desktop_mcp::claude_tools_json());
                }
            }

            let resp = ensure_success(
                client
                    .post(&url)
                    .headers(headers.clone())
                    .json(&payload)
                    .send()
                    .await?,
            )
            .await?;

            let mut round_text = String::new();
            let mut active_tool_blocks: std::collections::BTreeMap<u64, (String, String, String)> =
                std::collections::BTreeMap::new();

            stream_sse(resp, &ctx.cancel_token, |data| {
                let Ok(chunk) = serde_json::from_str::<Value>(data) else {
                    return Ok(());
                };
                match chunk.get("type").and_then(Value::as_str) {
                    Some("content_block_start") => {
                        let idx = chunk.get("index").and_then(Value::as_u64).unwrap_or(0);
                        if chunk.pointer("/content_block/type").and_then(Value::as_str)
                            == Some("tool_use")
                        {
                            let id = chunk
                                .pointer("/content_block/id")
                                .and_then(Value::as_str)
                                .unwrap_or("tool_call")
                                .to_string();
                            let name = chunk
                                .pointer("/content_block/name")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string();
                            active_tool_blocks.insert(idx, (id, name, String::new()));
                        }
                    }
                    Some("content_block_delta") => {
                        let idx = chunk.get("index").and_then(Value::as_u64).unwrap_or(0);
                        if let Some(delta) = chunk.pointer("/delta/text").and_then(Value::as_str) {
                            if !delta.is_empty() {
                                round_text.push_str(delta);
                                full_text.push_str(delta);
                                ctx.emit(StreamEvent::StateChanged {
                                    task_id: ctx.task_id.clone(),
                                    state: AppStateKind::Executing,
                                    label: Some("Streaming".to_string()),
                                });
                                ctx.emit(StreamEvent::TextDelta {
                                    task_id: ctx.task_id.clone(),
                                    delta: delta.to_string(),
                                });
                            }
                        } else if let Some(partial) =
                            chunk.pointer("/delta/partial_json").and_then(Value::as_str)
                        {
                            if let Some(entry) = active_tool_blocks.get_mut(&idx) {
                                entry.2.push_str(partial);
                            }
                        }
                    }
                    Some("message_start") => {
                        if let Some(inp) = chunk
                            .pointer("/message/usage/input_tokens")
                            .and_then(Value::as_u64)
                        {
                            usage.input_tokens = inp;
                            usage.total_tokens = usage.input_tokens + usage.output_tokens;
                        }
                    }
                    Some("message_delta") => {
                        if let Some(out) = chunk
                            .pointer("/usage/output_tokens")
                            .and_then(Value::as_u64)
                        {
                            usage.output_tokens = out;
                            usage.total_tokens = usage.input_tokens + usage.output_tokens;
                            ctx.emit(StreamEvent::Usage {
                                task_id: ctx.task_id.clone(),
                                usage: usage.clone(),
                            });
                        }
                    }
                    _ => {}
                }
                Ok(())
            })
            .await?;

            if active_tool_blocks.is_empty() {
                break;
            }

            let mut assistant_content = Vec::new();
            if !round_text.is_empty() {
                assistant_content.push(json!({ "type": "text", "text": round_text }));
            }
            let mut user_results = Vec::new();
            for (_idx, (id, name, json_str)) in active_tool_blocks {
                let args: Value = serde_json::from_str(&json_str).unwrap_or_else(|_| json!({}));
                assistant_content.push(json!({
                    "type": "tool_use",
                    "id": id,
                    "name": name,
                    "input": args
                }));
                let result_str = crate::desktop_mcp::invoke_tool_with_events(
                    &ctx,
                    &id,
                    &name,
                    &args,
                    &mut recorded_tools,
                )
                .await;
                user_results.push(json!({
                    "type": "tool_result",
                    "tool_use_id": id,
                    "content": result_str
                }));
            }
            messages.push(json!({ "role": "assistant", "content": assistant_content }));
            messages.push(json!({ "role": "user", "content": user_results }));
        }

        Ok(TurnOutcome {
            text: full_text,
            thinking: None,
            tools: recorded_tools,
            usage: if usage.total_tokens > 0 {
                Some(usage)
            } else {
                None
            },
            external_session_id: None,
        })
    }
}
