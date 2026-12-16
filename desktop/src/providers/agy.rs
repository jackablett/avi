use crate::error::{AviError, AviResult};
use crate::models::{
    AppStateKind, AttachmentKind, HealthLevel, McpTransport, ModelInfo, PermissionOption,
    ProviderCapabilities, ProviderConfig, ProviderHealth, StreamEvent, ToolActivity, TurnUsage,
};
use crate::providers::{
    compose_prompt_with_text_attachments, require_valid_project_dir, resolve_executable,
    AiConnector, ExecutionContext, TurnOutcome,
};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::time::{timeout, Duration};

#[derive(Default)]
pub struct AgyConnector;

impl AgyConnector {
    pub fn new() -> Self {
        Self
    }

    fn resolve_binary(config: &ProviderConfig) -> Option<PathBuf> {
        resolve_executable(config.executable_path.as_deref(), &["agy"], &[])
    }

    fn apply_env(cmd: &mut Command, config: &ProviderConfig) {
        for (k, v) in &config.env_vars {
            cmd.env(k, v);
        }
    }

    async fn read_version(binary: &PathBuf, config: &ProviderConfig) -> Option<String> {
        let _spawn_permit = crate::process::acquire_spawn_permit().await.ok()?;
        let mut cmd = crate::process::tokio_command(binary);
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Self::apply_env(&mut cmd, config);
        let output = timeout(Duration::from_secs(8), cmd.output())
            .await
            .ok()?
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = crate::process::decode_utf8_output(&output.stdout);
        let stderr = crate::process::decode_utf8_output(&output.stderr);
        let combined = if !stdout.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        combined
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_string)
    }

    async fn acp_handshake(
        binary: &PathBuf,
        config: &ProviderConfig,
        cwd: &PathBuf,
        mcp_servers: Vec<Value>,
    ) -> AviResult<(
        Child,
        ChildStdin,
        BufReader<tokio::process::ChildStdout>,
        Value,
        Value,
    )> {
        let mut cmd = crate::process::tokio_command(binary);
        cmd.arg("acp").arg("--stdio");
        if config.sandbox {
            cmd.arg("--sandbox");
        }
        for arg in &config.extra_args {
            if !arg.trim().is_empty() {
                cmd.arg(arg);
            }
        }
        cmd.current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Self::apply_env(&mut cmd, config);

        let mut child = cmd
            .spawn()
            .map_err(|e| AviError::Provider(format!("Failed to launch agy acp subprocess: {e}")))?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| AviError::Provider("Missing agy acp stdin".to_string()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AviError::Provider("Missing agy acp stdout".to_string()))?;
        let mut reader = BufReader::new(stdout);

        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": 1,
                "clientCapabilities": {},
                "clientInfo": {
                    "name": "avi",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        });
        write_json_line(&mut stdin, &init_req).await?;
        let init_resp = read_response_for_id(&mut reader, 1, Duration::from_secs(10)).await?;

        let new_session_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "session/new",
            "params": {
                "cwd": cwd.to_string_lossy(),
                "mcpServers": mcp_servers
            }
        });
        write_json_line(&mut stdin, &new_session_req).await?;
        let session_resp = read_response_for_id(&mut reader, 2, Duration::from_secs(15)).await?;

        Ok((child, stdin, reader, init_resp, session_resp))
    }

    async fn run_acp_turn(
        &self,
        binary: &PathBuf,
        config: &ProviderConfig,
        ctx: &ExecutionContext,
    ) -> AviResult<TurnOutcome> {
        let cwd = require_valid_project_dir(ctx.project_dir.as_deref())?;
        let http_mcps: Vec<Value> = ctx
            .mcp_servers
            .iter()
            .filter(|m| m.enabled && m.transport == McpTransport::Http)
            .filter_map(|m| {
                m.url.as_ref().map(|url| {
                    json!({
                        "type": "http",
                        "name": m.name,
                        "url": url,
                        "headers": []
                    })
                })
            })
            .collect();

        ctx.emit(StreamEvent::StateChanged {
            task_id: ctx.task_id.clone(),
            state: AppStateKind::Thinking,
            label: Some("Connecting to AGY ACP".to_string()),
        });

        let (mut child, mut stdin, mut reader, _init, session_resp) =
            Self::acp_handshake(binary, config, &cwd, http_mcps).await?;

        if let Some(err) = session_resp.get("error") {
            let _ = child.kill().await;
            return Err(classify_acp_error(err));
        }

        let session_id = session_resp
            .pointer("/result/sessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| AviError::Provider("AGY ACP did not return sessionId".to_string()))?
            .to_string();

        ctx.emit(StreamEvent::SessionBound {
            conversation_id: ctx.conversation_id.clone(),
            external_session_id: session_id.clone(),
        });

        let mut next_id: i64 = 3;

        if let Some(model_id) = ctx
            .model_id
            .as_deref()
            .or(config.default_model.as_deref())
            .filter(|s| !s.trim().is_empty())
        {
            let set_model = json!({
                "jsonrpc": "2.0",
                "id": next_id,
                "method": "session/set_model",
                "params": {
                    "sessionId": session_id,
                    "modelId": model_id
                }
            });
            next_id += 1;
            write_json_line(&mut stdin, &set_model).await?;
        }

        let mode_id = ctx.execution_mode.as_acp_mode();
        let set_mode = json!({
            "jsonrpc": "2.0",
            "id": next_id,
            "method": "session/set_mode",
            "params": {
                "sessionId": session_id,
                "modeId": mode_id
            }
        });
        next_id += 1;
        let _ = write_json_line(&mut stdin, &set_mode).await;

        let prompt_id = next_id;
        let prompt_blocks = build_acp_prompt_blocks(ctx, config);
        let prompt_req = json!({
            "jsonrpc": "2.0",
            "id": prompt_id,
            "method": "session/prompt",
            "params": {
                "sessionId": session_id,
                "prompt": prompt_blocks
            }
        });
        write_json_line(&mut stdin, &prompt_req).await?;

        let mut full_text = String::new();
        let mut full_thinking = String::new();
        let mut tools_map: HashMap<String, ToolActivity> = HashMap::new();
        let mut tool_order: Vec<String> = Vec::new();
        let mut final_usage: Option<TurnUsage> = None;
        let mut line = String::new();

        loop {
            line.clear();
            tokio::select! {
                _ = ctx.cancel_token.cancelled() => {
                    let cancel_notif = json!({
                        "jsonrpc": "2.0",
                        "method": "session/cancel",
                        "params": { "sessionId": session_id }
                    });
                    let _ = write_json_line(&mut stdin, &cancel_notif).await;
                    let _ = child.kill().await;
                    return Err(AviError::Cancelled);
                }
                read_res = reader.read_line(&mut line) => {
                    let bytes = read_res?;
                    if bytes == 0 {
                        let _ = child.wait().await;
                        break;
                    }
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                        continue;
                    };

                    if let Some(method) = msg.get("method").and_then(Value::as_str) {
                        match method {
                            "session/update" => {
                                handle_acp_session_update(
                                    &msg,
                                    ctx,
                                    &mut full_text,
                                    &mut full_thinking,
                                    &mut tools_map,
                                    &mut tool_order,
                                    &mut final_usage,
                                );
                            }
                            "session/request_permission" => {
                                let req_id_val = msg.get("id").cloned().unwrap_or(json!(1));
                                let req_id_str = req_id_val
                                    .as_str()
                                    .map(str::to_string)
                                    .unwrap_or_else(|| req_id_val.to_string());
                                let tool_call = msg.pointer("/params/toolCall");
                                let tool_name = tool_call
                                    .and_then(|t| t.get("name"))
                                    .and_then(Value::as_str)
                                    .unwrap_or("tool")
                                    .to_string();
                                let title = tool_call
                                    .and_then(|t| t.get("title"))
                                    .and_then(Value::as_str)
                                    .unwrap_or(&tool_name)
                                    .to_string();
                                let raw_input_val = tool_call.and_then(|t| t.get("rawInput"));
                                let command_preview = raw_input_val
                                    .map(|v| serde_json::to_string_pretty(v).unwrap_or_default());
                                let options: Vec<PermissionOption> = msg
                                    .pointer("/params/options")
                                    .and_then(Value::as_array)
                                    .map(|arr| {
                                        arr.iter()
                                            .filter_map(|o| {
                                                Some(PermissionOption {
                                                    option_id: o.get("optionId")?.as_str()?.to_string(),
                                                    name: o.get("name")?.as_str()?.to_string(),
                                                    kind: o
                                                        .get("kind")
                                                        .and_then(Value::as_str)
                                                        .unwrap_or("allow_once")
                                                        .to_string(),
                                                })
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_else(|| {
                                        vec![
                                            PermissionOption {
                                                option_id: "allow".to_string(),
                                                name: "Allow".to_string(),
                                                kind: "allow_once".to_string(),
                                            },
                                            PermissionOption {
                                                option_id: "deny".to_string(),
                                                name: "Deny".to_string(),
                                                kind: "reject_once".to_string(),
                                            },
                                        ]
                                    });

                                let chosen = match crate::safety::evaluate_permission_request(
                                    ctx.execution_mode,
                                    &tool_name,
                                    &title,
                                    raw_input_val,
                                    &options,
                                ) {
                                    crate::safety::PermissionDecision::Allow(auto_id) => {
                                        ctx.emit(StreamEvent::StateChanged {
                                            task_id: ctx.task_id.clone(),
                                            state: AppStateKind::Executing,
                                            label: Some(title.clone()),
                                        });
                                        auto_id
                                    }
                                    crate::safety::PermissionDecision::Deny(deny_id, reason) => {
                                        ctx.emit(StreamEvent::ToolCall {
                                            task_id: ctx.task_id.clone(),
                                            tool: ToolActivity {
                                                id: req_id_str.clone(),
                                                name: tool_name.clone(),
                                                title: format!("Blocked {tool_name}"),
                                                kind: "safety".to_string(),
                                                status: "blocked".to_string(),
                                                input_preview: None,
                                                output_preview: Some(reason),
                                            },
                                        });
                                        deny_id
                                    }
                                    crate::safety::PermissionDecision::Ask(reason) => {
                                        ctx.emit(StreamEvent::StateChanged {
                                            task_id: ctx.task_id.clone(),
                                            state: AppStateKind::AwaitingApproval,
                                            label: Some(format!("Approve {tool_name}")),
                                        });

                                        let preview = command_preview.or(Some(reason));
                                        let rx = ctx.request_permission(
                                            req_id_str,
                                            title,
                                            tool_name,
                                            preview,
                                            options,
                                        );

                                        tokio::select! {
                                            _ = ctx.cancel_token.cancelled() => {
                                                let cancel_notif = json!({
                                                    "jsonrpc": "2.0",
                                                    "method": "session/cancel",
                                                    "params": { "sessionId": session_id }
                                                });
                                                let _ = write_json_line(&mut stdin, &cancel_notif).await;
                                                let _ = child.kill().await;
                                                return Err(AviError::Cancelled);
                                            }
                                            ans = rx => ans.unwrap_or_else(|_| "deny".to_string())
                                        }
                                    }
                                };

                                let reply = json!({
                                    "jsonrpc": "2.0",
                                    "id": req_id_val,
                                    "result": {
                                        "outcome": {
                                            "outcome": "selected",
                                            "optionId": chosen
                                        }
                                    }
                                });
                                write_json_line(&mut stdin, &reply).await?;
                                ctx.emit(StreamEvent::StateChanged {
                                    task_id: ctx.task_id.clone(),
                                    state: AppStateKind::Executing,
                                    label: Some("Executing".to_string()),
                                });
                            }
                            _ => {}
                        }
                    } else if msg.get("id").and_then(Value::as_i64) == Some(prompt_id) {
                        if let Some(err) = msg.get("error") {
                            let _ = child.kill().await;
                            return Err(classify_acp_error(err));
                        }
                        if let Some(usage) = msg.pointer("/result/usage") {
                            final_usage = Some(parse_usage(usage, final_usage.as_ref()));
                            if let Some(u) = final_usage.clone() {
                                ctx.emit(StreamEvent::Usage {
                                    task_id: ctx.task_id.clone(),
                                    usage: u,
                                });
                            }
                        }
                        break;
                    }
                }
            }
        }

        let _ = child.kill().await;
        let ordered_tools = tool_order
            .into_iter()
            .filter_map(|id| tools_map.remove(&id))
            .collect();

        Ok(TurnOutcome {
            text: full_text,
            thinking: if full_thinking.is_empty() {
                None
            } else {
                Some(full_thinking)
            },
            tools: ordered_tools,
            usage: final_usage,
            external_session_id: Some(session_id),
        })
    }

    async fn run_stream_json_fallback(
        &self,
        binary: &PathBuf,
        config: &ProviderConfig,
        ctx: &ExecutionContext,
    ) -> AviResult<TurnOutcome> {
        let cwd = require_valid_project_dir(ctx.project_dir.as_deref())?;
        let base_prompt = compose_prompt_with_text_attachments(&ctx.prompt, &ctx.attachments);
        let prompt_text = if ctx.app_handle.is_some() {
            format!(
                "{}\n\n{base_prompt}",
                crate::providers::build_global_system_prompt(ctx, config)
            )
        } else {
            base_prompt
        };

        let _spawn_permit = crate::process::acquire_spawn_permit().await?;
        let mut cmd = crate::process::tokio_command(binary);
        cmd.arg(format!("--print={prompt_text}"))
            .arg("--output-format")
            .arg("stream-json");

        if let Some(model_id) = ctx
            .model_id
            .as_deref()
            .or(config.default_model.as_deref())
            .filter(|s| !s.trim().is_empty())
        {
            cmd.arg("--model").arg(model_id);
        }

        let mode_flag = match ctx.execution_mode {
            crate::models::ExecutionMode::AcceptEdits => Some("accept-edits"),
            crate::models::ExecutionMode::Auto => Some("auto"),
            crate::models::ExecutionMode::Plan => Some("plan"),
            crate::models::ExecutionMode::Default => None,
        };
        if let Some(m) = mode_flag {
            cmd.arg("--mode").arg(m);
        }
        if config.sandbox {
            cmd.arg("--sandbox");
        }
        for arg in &config.extra_args {
            if !arg.trim().is_empty() {
                cmd.arg(arg);
            }
        }

        cmd.current_dir(&cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Self::apply_env(&mut cmd, config);

        let mut child = cmd
            .spawn()
            .map_err(|e| AviError::Provider(format!("Failed to launch agy CLI: {e}")))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AviError::Provider("Missing agy stdout".to_string()))?;
        let mut reader = BufReader::new(stdout);

        let mut full_text = String::new();
        let mut session_id: Option<String> = None;
        let mut final_usage: Option<TurnUsage> = None;
        let mut line = String::new();

        ctx.emit(StreamEvent::StateChanged {
            task_id: ctx.task_id.clone(),
            state: AppStateKind::Thinking,
            label: Some("Running AGY CLI".to_string()),
        });

        loop {
            line.clear();
            tokio::select! {
                _ = ctx.cancel_token.cancelled() => {
                    let _ = child.kill().await;
                    return Err(AviError::Cancelled);
                }
                res = reader.read_line(&mut line) => {
                    let bytes = res?;
                    if bytes == 0 {
                        break;
                    }
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                        continue;
                    };
                    match val.get("event").and_then(Value::as_str) {
                        Some("init") => {
                            if let Some(cid) = val.get("conversation_id").and_then(Value::as_str) {
                                session_id = Some(cid.to_string());
                                ctx.emit(StreamEvent::SessionBound {
                                    conversation_id: ctx.conversation_id.clone(),
                                    external_session_id: cid.to_string(),
                                });
                            }
                        }
                        Some("step_update") => {
                            if let Some(delta) = val.pointer("/step_update/text_delta").and_then(Value::as_str) {
                                if !delta.is_empty() {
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
                            }
                        }
                        Some("result") => {
                            if full_text.is_empty() {
                                if let Some(resp) = val.pointer("/result/response").and_then(Value::as_str) {
                                    full_text.push_str(resp);
                                    ctx.emit(StreamEvent::TextDelta {
                                        task_id: ctx.task_id.clone(),
                                        delta: resp.to_string(),
                                    });
                                }
                            }
                            if let Some(u) = val.pointer("/result/usage") {
                                final_usage = Some(TurnUsage {
                                    input_tokens: u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0),
                                    output_tokens: u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0),
                                    total_tokens: u.get("total_tokens").and_then(Value::as_u64).unwrap_or(0),
                                    context_used: None,
                                    context_limit: None,
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        let status = child.wait().await?;
        if !status.success() && full_text.is_empty() {
            return Err(AviError::Provider(format!(
                "agy CLI exited with status {status}"
            )));
        }

        Ok(TurnOutcome {
            text: full_text,
            thinking: None,
            tools: Vec::new(),
            usage: final_usage,
            external_session_id: session_id,
        })
    }
}

#[async_trait]
impl AiConnector for AgyConnector {
    fn capabilities(&self, _config: &ProviderConfig) -> ProviderCapabilities {
        ProviderCapabilities {
            streaming: true,
            vision: true,
            tools: true,
            sessions: true,
            model_discovery: true,
            permissions: true,
            working_directory: true,
        }
    }

    async fn probe(&self, config: &ProviderConfig) -> AviResult<ProviderHealth> {
        let Some(binary) = Self::resolve_binary(config) else {
            return Ok(ProviderHealth {
                level: HealthLevel::MissingBinary,
                message: "AGY CLI executable not found on PATH or configured path".to_string(),
                version: None,
                resolved_path: None,
                auth_methods: Vec::new(),
            });
        };

        let version = Self::read_version(&binary, config).await;
        let resolved_path = Some(binary.to_string_lossy().to_string());
        if !config.use_acp {
            return Ok(ProviderHealth {
                level: if version.is_some() {
                    HealthLevel::Ready
                } else {
                    HealthLevel::Unavailable
                },
                message: if version.is_some() {
                    "AGY CLI ready".to_string()
                } else {
                    "AGY CLI executable failed to respond".to_string()
                },
                version,
                resolved_path,
                auth_methods: Vec::new(),
            });
        }

        let cwd = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));

        match Self::acp_handshake(&binary, config, &cwd, Vec::new()).await {
            Ok((mut child, _stdin, _reader, init_resp, session_resp)) => {
                let _ = child.kill().await;
                let auth_methods = init_resp
                    .pointer("/result/authMethods")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|m| {
                                m.get("name").and_then(Value::as_str).map(str::to_string)
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                if let Some(err) = session_resp.get("error") {
                    let msg = err
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("Authentication required")
                        .to_string();
                    return Ok(ProviderHealth {
                        level: HealthLevel::AuthRequired,
                        message: msg,
                        version,
                        resolved_path,
                        auth_methods,
                    });
                }

                let tier = session_resp
                    .pointer("/result/_meta/antigravity/tier/name")
                    .and_then(Value::as_str)
                    .map(|t| format!(" ({t})"))
                    .unwrap_or_default();

                Ok(ProviderHealth {
                    level: HealthLevel::Ready,
                    message: format!("AGY ACP ready{tier}"),
                    version,
                    resolved_path,
                    auth_methods,
                })
            }
            Err(e) => {
                let err_text = e.to_string();
                let lower = err_text.to_ascii_lowercase();
                if lower.contains("auth")
                    || lower.contains("login")
                    || lower.contains("sign in")
                    || lower.contains("unauthorized")
                    || lower.contains("401")
                {
                    return Ok(ProviderHealth {
                        level: HealthLevel::AuthRequired,
                        message: err_text,
                        version,
                        resolved_path,
                        auth_methods: Vec::new(),
                    });
                }
                if version.is_some() {
                    return Ok(ProviderHealth {
                        level: HealthLevel::Ready,
                        message: "AGY CLI ready".to_string(),
                        version,
                        resolved_path,
                        auth_methods: Vec::new(),
                    });
                }
                Ok(ProviderHealth {
                    level: HealthLevel::Unavailable,
                    message: err_text,
                    version,
                    resolved_path,
                    auth_methods: Vec::new(),
                })
            }
        }
    }

    async fn discover_models(&self, config: &ProviderConfig) -> AviResult<Vec<ModelInfo>> {
        let binary = Self::resolve_binary(config)
            .ok_or_else(|| AviError::NotFound("AGY CLI executable not found".to_string()))?;
        let cwd = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));

        if let Ok((mut child, _stdin, _reader, _init, session_resp)) =
            Self::acp_handshake(&binary, config, &cwd, Vec::new()).await
        {
            let _ = child.kill().await;
            if let Some(arr) = session_resp
                .pointer("/result/models/availableModels")
                .and_then(Value::as_array)
            {
                let models: Vec<ModelInfo> = arr
                    .iter()
                    .filter_map(|m| {
                        let id = m.get("modelId")?.as_str()?.to_string();
                        let name = m
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or(&id)
                            .to_string();
                        Some(ModelInfo {
                            id,
                            name,
                            context_window: Some(1_048_576),
                            supports_vision: true,
                            supports_tools: true,
                        })
                    })
                    .collect();
                if !models.is_empty() {
                    return Ok(models);
                }
            }
        }

        let _spawn_permit = crate::process::acquire_spawn_permit().await?;
        let mut cmd = crate::process::tokio_command(&binary);
        cmd.arg("models")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Self::apply_env(&mut cmd, config);
        let output = timeout(Duration::from_secs(12), cmd.output())
            .await
            .map_err(|_| AviError::Provider("Timed out running agy models".to_string()))??;
        let stdout = crate::process::decode_utf8_output(&output.stdout);
        let models: Vec<ModelInfo> = stdout
            .lines()
            .filter_map(|line| {
                let clean = line.trim();
                if clean.is_empty() || clean.starts_with("Fetching") {
                    return None;
                }
                let mut parts = clean.splitn(2, char::is_whitespace);
                let id = parts.next()?.trim();
                if id.is_empty() {
                    return None;
                }
                let name = parts
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(id);
                Some(ModelInfo {
                    id: id.to_string(),
                    name: name.to_string(),
                    context_window: Some(1_048_576),
                    supports_vision: true,
                    supports_tools: true,
                })
            })
            .collect();
        Ok(models)
    }

    async fn run_turn(
        &self,
        config: &ProviderConfig,
        ctx: ExecutionContext,
    ) -> AviResult<TurnOutcome> {
        let binary = Self::resolve_binary(config).ok_or_else(|| {
            AviError::NotFound(
                "AGY CLI executable not found. Configure its path in Settings > CLI Agents."
                    .to_string(),
            )
        })?;

        if config.use_acp {
            match self.run_acp_turn(&binary, config, &ctx).await {
                Ok(outcome) => Ok(outcome),
                Err(AviError::Cancelled) => Err(AviError::Cancelled),
                Err(AviError::AuthRequired(msg)) => Err(AviError::AuthRequired(msg)),
                Err(e) => {
                    tracing::warn!("ACP turn failed ({e}); attempting stream-json fallback");
                    self.run_stream_json_fallback(&binary, config, &ctx).await
                }
            }
        } else {
            self.run_stream_json_fallback(&binary, config, &ctx).await
        }
    }
}

async fn write_json_line(stdin: &mut ChildStdin, val: &Value) -> AviResult<()> {
    let mut bytes = serde_json::to_vec(val)?;
    bytes.push(b'\n');
    stdin.write_all(&bytes).await?;
    stdin.flush().await?;
    Ok(())
}

async fn read_response_for_id(
    reader: &mut BufReader<tokio::process::ChildStdout>,
    target_id: i64,
    max_wait: Duration,
) -> AviResult<Value> {
    let fut = async {
        let mut buf = String::new();
        loop {
            buf.clear();
            let n = reader.read_line(&mut buf).await?;
            if n == 0 {
                return Err(AviError::Provider(
                    "AGY ACP process closed stdout unexpectedly".to_string(),
                ));
            }
            let trimmed = buf.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                if val.get("id").and_then(Value::as_i64) == Some(target_id) {
                    return Ok(val);
                }
            }
        }
    };
    timeout(max_wait, fut)
        .await
        .map_err(|_| AviError::Provider("Timed out waiting for AGY ACP response".to_string()))?
}

fn classify_acp_error(err: &Value) -> AviError {
    let code = err.get("code").and_then(Value::as_i64).unwrap_or(0);
    let msg = err
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("Unknown ACP error")
        .to_string();
    if code == -32000 || msg.to_lowercase().contains("authentication") {
        AviError::AuthRequired(format!(
            "{msg}. Run `agy` or `agy acp --login` in your terminal to sign in."
        ))
    } else {
        AviError::Provider(msg)
    }
}

fn build_acp_prompt_blocks(ctx: &ExecutionContext, config: &ProviderConfig) -> Vec<Value> {
    let mut blocks = Vec::new();

    for att in &ctx.attachments {
        if matches!(
            att.kind,
            AttachmentKind::ScreenCapture | AttachmentKind::AnnotatedScreen
        ) {
            if let Some(b64) = &att.image_base64 {
                blocks.push(json!({
                    "type": "image",
                    "data": b64,
                    "mimeType": att.mime_type.as_deref().unwrap_or("image/png")
                }));
            }
        }
    }

    let mut text = compose_prompt_with_text_attachments(&ctx.prompt, &ctx.attachments);
    if ctx.history.len() > 1 {
        let prior: Vec<String> = ctx
            .history
            .iter()
            .rev()
            .skip(1)
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|m| {
                let role = match m.role {
                    crate::models::MessageRole::User => "User",
                    crate::models::MessageRole::Assistant => "Assistant",
                    crate::models::MessageRole::System => "System",
                };
                format!("{role}: {}", m.content)
            })
            .collect();
        if !prior.is_empty() {
            text = format!(
                "Recent conversation context:\n{}\n\nCurrent request:\n{}",
                prior.join("\n"),
                text
            );
        }
    }
    if ctx.app_handle.is_some() {
        text = format!(
            "{}\n\n{text}",
            crate::providers::build_global_system_prompt(ctx, config)
        );
    }

    blocks.push(json!({
        "type": "text",
        "text": text
    }));
    blocks
}

fn handle_acp_session_update(
    msg: &Value,
    ctx: &ExecutionContext,
    full_text: &mut String,
    full_thinking: &mut String,
    tools_map: &mut HashMap<String, ToolActivity>,
    tool_order: &mut Vec<String>,
    final_usage: &mut Option<TurnUsage>,
) {
    let Some(update) = msg.pointer("/params/update") else {
        return;
    };
    let kind = update
        .get("sessionUpdate")
        .and_then(Value::as_str)
        .unwrap_or("");

    match kind {
        "session_info_update" => {
            if let Some(title) = update.get("title").and_then(Value::as_str) {
                ctx.emit(StreamEvent::TitleUpdated {
                    conversation_id: ctx.conversation_id.clone(),
                    title: title.to_string(),
                });
            }
        }
        "agent_message_chunk" => {
            if let Some(text) = update.pointer("/content/text").and_then(Value::as_str) {
                if !text.is_empty() {
                    full_text.push_str(text);
                    ctx.emit(StreamEvent::StateChanged {
                        task_id: ctx.task_id.clone(),
                        state: AppStateKind::Executing,
                        label: Some("Responding".to_string()),
                    });
                    ctx.emit(StreamEvent::TextDelta {
                        task_id: ctx.task_id.clone(),
                        delta: text.to_string(),
                    });
                }
            }
        }
        "agent_thought_chunk" => {
            if let Some(text) = update.pointer("/content/text").and_then(Value::as_str) {
                let trimmed = text.trim();
                let is_dupe_block =
                    trimmed.len() > 24 && full_thinking.trim_end().ends_with(trimmed);
                if !text.is_empty() && !is_dupe_block {
                    full_thinking.push_str(text);
                    ctx.emit(StreamEvent::ThoughtDelta {
                        task_id: ctx.task_id.clone(),
                        delta: text.to_string(),
                    });
                }
            }
        }
        "tool_call" | "tool_call_update" => {
            let call_id = update
                .get("toolCallId")
                .and_then(Value::as_str)
                .unwrap_or("tool")
                .to_string();
            let name = update
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("tool")
                .to_string();
            let title = update
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(&name)
                .to_string();
            let tool_kind = update
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("tool")
                .to_string();
            let status = update
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("in_progress")
                .to_string();
            let input_preview = update
                .get("rawInput")
                .or_else(|| update.get("args"))
                .map(|v| serde_json::to_string(v).unwrap_or_default());
            let output_preview = update
                .pointer("/rawOutput/output")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    update
                        .get("rawOutput")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .or_else(|| {
                    update
                        .get("content")
                        .and_then(Value::as_array)
                        .and_then(|arr| arr.first())
                        .and_then(|item| item.pointer("/content/text"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                });

            if !tools_map.contains_key(&call_id) {
                tool_order.push(call_id.clone());
            }
            let entry = ToolActivity {
                id: call_id.clone(),
                name,
                title: title.clone(),
                kind: tool_kind,
                status: status.clone(),
                input_preview,
                output_preview,
            };
            tools_map.insert(call_id, entry.clone());

            ctx.emit(StreamEvent::StateChanged {
                task_id: ctx.task_id.clone(),
                state: AppStateKind::Executing,
                label: Some(title),
            });
            ctx.emit(StreamEvent::ToolCall {
                task_id: ctx.task_id.clone(),
                tool: entry,
            });
        }
        "usage_update" => {
            let used = update.get("used").and_then(Value::as_u64);
            let size = update.get("size").and_then(Value::as_u64);
            let mut parsed = if let Some(turn_u) = update.pointer("/_meta/antigravity/turnUsage") {
                parse_usage(turn_u, final_usage.as_ref())
            } else {
                final_usage.clone().unwrap_or(TurnUsage {
                    input_tokens: 0,
                    output_tokens: 0,
                    total_tokens: 0,
                    context_used: used,
                    context_limit: size,
                })
            };
            if used.is_some() {
                parsed.context_used = used;
            }
            if size.is_some() {
                parsed.context_limit = size;
            }
            *final_usage = Some(parsed.clone());
            ctx.emit(StreamEvent::Usage {
                task_id: ctx.task_id.clone(),
                usage: parsed,
            });
        }
        _ => {}
    }
}

fn parse_usage(val: &Value, prev: Option<&TurnUsage>) -> TurnUsage {
    TurnUsage {
        input_tokens: val.get("inputTokens").and_then(Value::as_u64).unwrap_or(0),
        output_tokens: val.get("outputTokens").and_then(Value::as_u64).unwrap_or(0),
        total_tokens: val.get("totalTokens").and_then(Value::as_u64).unwrap_or(0),
        context_used: prev.and_then(|u| u.context_used),
        context_limit: prev.and_then(|u| u.context_limit),
    }
}
