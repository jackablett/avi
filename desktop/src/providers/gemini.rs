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
use serde_json::{json, Value};

#[derive(Default)]
pub struct GeminiConnector;

impl GeminiConnector {
    pub fn new() -> Self {
        Self
    }

    fn base_url(config: &ProviderConfig) -> String {
        trim_base_url(
            config.base_url.as_deref(),
            "https://generativelanguage.googleapis.com/v1beta",
        )
    }
}

#[async_trait]
impl AiConnector for GeminiConnector {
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
            "Gemini API key not configured in OS keychain",
            Self::base_url(config),
        )
        .await
    }

    async fn discover_models(&self, config: &ProviderConfig) -> AviResult<Vec<ModelInfo>> {
        let key = load_api_key(config)?
            .ok_or_else(|| AviError::AuthRequired("Missing Gemini API key".to_string()))?;
        let client = build_client()?;
        let headers = build_headers(config)?;
        let url = format!("{}/models?key={key}", Self::base_url(config));
        let resp = ensure_success(client.get(url).headers(headers).send().await?).await?;
        let body: Value = resp.json().await?;

        let models = body
            .get("models")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        let methods = m
                            .get("supportedGenerationMethods")
                            .and_then(Value::as_array)?;
                        let supports_generate = methods
                            .iter()
                            .any(|v| v.as_str() == Some("generateContent"));
                        if !supports_generate {
                            return None;
                        }
                        let raw_name = m.get("name")?.as_str()?;
                        let id = raw_name
                            .strip_prefix("models/")
                            .unwrap_or(raw_name)
                            .to_string();
                        let display = m
                            .get("displayName")
                            .and_then(Value::as_str)
                            .unwrap_or(&id)
                            .to_string();
                        let context_window = m.get("inputTokenLimit").and_then(Value::as_u64);
                        Some(ModelInfo {
                            id,
                            name: display,
                            context_window,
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
            .ok_or_else(|| AviError::AuthRequired("Missing Gemini API key".to_string()))?;
        let model = ctx
            .model_id
            .clone()
            .or_else(|| config.default_model.clone())
            .or_else(|| crate::providers::pick_preferred_default_model(config.kind, &config.models))
            .ok_or_else(|| {
                AviError::Provider(
                    "No Gemini model selected. Fetch models in Settings first.".to_string(),
                )
            })?;

        let client = build_client()?;
        let headers = build_headers(config)?;

        let mut contents: Vec<Value> = ctx
            .history
            .iter()
            .take(ctx.history.len().saturating_sub(1))
            .map(|m| {
                let role = match m.role {
                    MessageRole::Assistant => "model",
                    _ => "user",
                };
                json!({ "role": role, "parts": [{ "text": m.content }] })
            })
            .collect();

        let prompt_text = compose_prompt_with_text_attachments(&ctx.prompt, &ctx.attachments);
        let mut user_parts = vec![json!({ "text": prompt_text })];
        for att in &ctx.attachments {
            if matches!(
                att.kind,
                AttachmentKind::ScreenCapture | AttachmentKind::AnnotatedScreen
            ) {
                if let Some(b64) = &att.image_base64 {
                    user_parts.push(json!({
                        "inlineData": {
                            "mimeType": att.mime_type.as_deref().unwrap_or("image/png"),
                            "data": b64
                        }
                    }));
                }
            }
        }
        contents.push(json!({ "role": "user", "parts": user_parts }));

        ctx.emit(StreamEvent::StateChanged {
            task_id: ctx.task_id.clone(),
            state: AppStateKind::Thinking,
            label: Some(format!("Querying {model}")),
        });

        let url = format!(
            "{}/models/{}:streamGenerateContent?alt=sse&key={}",
            Self::base_url(config),
            model,
            key
        );

        let mut full_text = String::new();
        let mut recorded_tools = Vec::new();
        let mut usage: Option<TurnUsage> = None;

        for round in 0..6 {
            let mut body = json!({ "contents": contents });
            if ctx.app_handle.is_some() {
                body["systemInstruction"] = json!({
                    "parts": [{ "text": crate::providers::build_global_system_prompt(&ctx, config) }]
                });
                if ctx
                    .mcp_servers
                    .iter()
                    .any(|m| m.enabled && m.id == "avi-desktop")
                {
                    body["tools"] = json!([{ "functionDeclarations": crate::desktop_mcp::gemini_tools_json() }]);
                }
            }

            let resp = ensure_success(
                client
                    .post(&url)
                    .headers(headers.clone())
                    .json(&body)
                    .send()
                    .await?,
            )
            .await?;

            let mut model_parts: Vec<Value> = Vec::new();
            let mut function_calls: Vec<(String, Value)> = Vec::new();

            stream_sse(resp, &ctx.cancel_token, |data| {
                let Ok(chunk) = serde_json::from_str::<Value>(data) else {
                    return Ok(());
                };
                if let Some(parts) = chunk
                    .pointer("/candidates/0/content/parts")
                    .and_then(Value::as_array)
                {
                    for part in parts {
                        if let Some(text) = part.get("text").and_then(Value::as_str) {
                            if !text.is_empty() {
                                full_text.push_str(text);
                                model_parts.push(json!({ "text": text }));
                                ctx.emit(StreamEvent::StateChanged {
                                    task_id: ctx.task_id.clone(),
                                    state: AppStateKind::Executing,
                                    label: Some("Streaming".to_string()),
                                });
                                ctx.emit(StreamEvent::TextDelta {
                                    task_id: ctx.task_id.clone(),
                                    delta: text.to_string(),
                                });
                            }
                        }
                        if let Some(fc) = part.get("functionCall") {
                            if let Some(name) = fc.get("name").and_then(Value::as_str) {
                                let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                                model_parts.push(part.clone());
                                function_calls.push((name.to_string(), args));
                            }
                        }
                    }
                }
                if let Some(meta) = chunk.get("usageMetadata") {
                    let parsed = TurnUsage {
                        input_tokens: meta
                            .get("promptTokenCount")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        output_tokens: meta
                            .get("candidatesTokenCount")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        total_tokens: meta
                            .get("totalTokenCount")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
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

            if function_calls.is_empty() {
                break;
            }

            contents.push(json!({ "role": "model", "parts": model_parts }));
            let mut response_parts = Vec::new();
            for (idx, (name, args)) in function_calls.into_iter().enumerate() {
                let call_id = format!("gemini_{round}_{idx}");
                let result_str = crate::desktop_mcp::invoke_tool_with_events(
                    &ctx,
                    &call_id,
                    &name,
                    &args,
                    &mut recorded_tools,
                )
                .await;
                let parsed_result: Value = serde_json::from_str(&result_str)
                    .unwrap_or_else(|_| json!({ "output": result_str }));
                response_parts.push(json!({
                    "functionResponse": {
                        "name": name,
                        "response": parsed_result
                    }
                }));
            }
            contents.push(json!({ "role": "user", "parts": response_parts }));
        }

        Ok(TurnOutcome {
            text: full_text,
            thinking: None,
            tools: recorded_tools,
            usage,
            external_session_id: None,
        })
    }
}
