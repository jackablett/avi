use crate::error::{AviError, AviResult};
use crate::models::{
    AppStateKind, ExecutionMode, HealthLevel, McpTransport, MessageRole, ModelInfo,
    ProviderCapabilities, ProviderConfig, ProviderHealth, ProviderKind, StreamEvent, ToolActivity,
    TurnUsage,
};
use crate::providers::http_shared::{build_client, ensure_success};
use crate::providers::{
    compose_prompt_with_text_attachments, require_valid_project_dir, resolve_executable,
    AiConnector, ExecutionContext, TurnOutcome,
};
use crate::secrets::SecretStore;
use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::time::{timeout, Duration};

pub struct CustomCliConnector;

pub fn parse_codex_models_json(raw: &str) -> Vec<ModelInfo> {
    let Ok(parsed) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(items) = parsed.get("models").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut models = Vec::new();
    for item in items {
        let visibility = item
            .get("visibility")
            .and_then(Value::as_str)
            .unwrap_or("list");
        if visibility == "hide" {
            continue;
        }
        let Some(id) = item
            .get("slug")
            .or_else(|| item.get("id"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let name = item
            .get("display_name")
            .or_else(|| item.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(id)
            .to_string();
        let context_window = item.get("context_window").and_then(Value::as_u64);
        let supports_vision = item
            .get("input_modalities")
            .and_then(Value::as_array)
            .map(|mods| mods.iter().any(|m| m.as_str() == Some("image")))
            .unwrap_or(true);
        models.push(ModelInfo {
            id: id.to_string(),
            name,
            context_window,
            supports_vision,
            supports_tools: true,
        });
    }
    models
}

fn codex_home_dir() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".codex")))
}

fn claude_home_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".claude")))
}

fn merge_unique_models(primary: Vec<ModelInfo>, fallback: &[ModelInfo]) -> Vec<ModelInfo> {
    let mut out = Vec::new();
    for model in primary.into_iter().chain(fallback.iter().cloned()) {
        if !out
            .iter()
            .any(|existing: &ModelInfo| existing.id == model.id)
        {
            out.push(model);
        }
    }
    out
}

fn build_cli_prompt(ctx: &ExecutionContext, config: &ProviderConfig) -> String {
    let current = compose_prompt_with_text_attachments(&ctx.prompt, &ctx.attachments);
    let mut sections = Vec::new();
    if ctx.app_handle.is_some() {
        sections.push(crate::providers::build_global_system_prompt(ctx, config));
    }
    let needs_inline_history =
        !matches!(config.kind, ProviderKind::ClaudeCode) || ctx.external_session_id.is_none();
    if needs_inline_history && ctx.history.len() > 1 {
        let prior_end = ctx.history.len().saturating_sub(1);
        let start = prior_end.saturating_sub(8);
        let mut convo_lines = Vec::new();
        for msg in &ctx.history[start..prior_end] {
            let role_label = match msg.role {
                MessageRole::User => "User",
                MessageRole::Assistant => "Assistant",
                MessageRole::System => "System",
            };
            let trimmed = msg.content.trim();
            if !trimmed.is_empty() {
                let clipped: String = trimmed.chars().take(1200).collect();
                convo_lines.push(format!("{role_label}: {clipped}"));
            }
        }
        if !convo_lines.is_empty() {
            sections.push(format!(
                "Recent conversation:\n{}",
                convo_lines.join("\n\n")
            ));
        }
    }
    sections.push(current);
    sections.join("\n\n")
}

fn claude_mcp_config_json(ctx: &ExecutionContext) -> Option<String> {
    let mut servers = Map::new();
    for srv in ctx.mcp_servers.iter().filter(|m| m.enabled) {
        let transport_str = match srv.transport {
            McpTransport::Http => "http",
            McpTransport::Stdio => "stdio",
        };
        let verdict = crate::safety::check_mcp_server(
            &srv.id,
            transport_str,
            srv.command.as_deref(),
            &srv.args,
            srv.url.as_deref(),
        );
        if verdict.level == crate::safety::TrustLevel::Block {
            continue;
        }
        match srv.transport {
            McpTransport::Http => {
                if let Some(ref url) = srv.url {
                    servers.insert(
                        srv.id.clone(),
                        json!({
                            "type": "http",
                            "url": url,
                        }),
                    );
                }
            }
            McpTransport::Stdio => {
                if let Some(ref command) = srv.command {
                    let mut entry = Map::new();
                    entry.insert("type".to_string(), json!("stdio"));
                    entry.insert("command".to_string(), json!(command));
                    entry.insert("args".to_string(), json!(srv.args));
                    if !srv.env_vars.is_empty() {
                        entry.insert("env".to_string(), json!(srv.env_vars));
                    }
                    servers.insert(srv.id.clone(), Value::Object(entry));
                }
            }
        }
    }
    if servers.is_empty() {
        None
    } else {
        Some(json!({ "mcpServers": servers }).to_string())
    }
}

fn upsert_tool_activity(
    recorded: &mut Vec<ToolActivity>,
    tool: ToolActivity,
    ctx: &ExecutionContext,
) {
    if let Some(existing) = recorded.iter_mut().find(|item| item.id == tool.id) {
        *existing = tool.clone();
    } else {
        recorded.push(tool.clone());
    }
    ctx.emit(StreamEvent::ToolCall {
        task_id: ctx.task_id.clone(),
        tool,
    });
}

impl Default for CustomCliConnector {
    fn default() -> Self {
        Self::new()
    }
}

impl CustomCliConnector {
    pub fn new() -> Self {
        Self
    }

    fn default_candidates(kind: ProviderKind) -> &'static [&'static str] {
        match kind {
            ProviderKind::ClaudeCode => &["claude"],
            ProviderKind::CodexCli => &["codex"],
            _ => &[],
        }
    }

    fn resolve_binary(config: &ProviderConfig) -> Option<PathBuf> {
        resolve_executable(
            config.executable_path.as_deref(),
            Self::default_candidates(config.kind),
            &[],
        )
    }

    fn build_custom_args(
        config: &ProviderConfig,
        prompt: &str,
        model: Option<&str>,
        cwd: &str,
    ) -> Vec<String> {
        let template_args = if !config.extra_args.is_empty() {
            config.extra_args.clone()
        } else {
            vec!["{prompt}".to_string()]
        };
        let mut args = Vec::new();
        let mut injected_prompt = false;
        for raw in template_args {
            if raw.contains("{model}") {
                if let Some(m) = model {
                    args.push(raw.replace("{model}", m));
                }
                continue;
            }
            if raw.contains("{prompt}") {
                injected_prompt = true;
                args.push(raw.replace("{prompt}", prompt));
                continue;
            }
            args.push(raw.replace("{cwd}", cwd));
        }
        if !injected_prompt {
            args.push(prompt.to_string());
        }
        args
    }

    fn build_claude_args(
        config: &ProviderConfig,
        ctx: &ExecutionContext,
        prompt: &str,
        model: Option<&str>,
    ) -> Vec<String> {
        let mut args = vec![
            "-p".to_string(),
            "--output-format".to_string(),
            "stream-json".to_string(),
            "--verbose".to_string(),
            "--include-partial-messages".to_string(),
        ];
        let perm_mode = match ctx.execution_mode {
            ExecutionMode::Auto => "bypassPermissions",
            ExecutionMode::Plan => "plan",
            ExecutionMode::AcceptEdits | ExecutionMode::Default => "acceptEdits",
        };
        args.push("--permission-mode".to_string());
        args.push(perm_mode.to_string());
        if let Some(m) = model {
            args.push("--model".to_string());
            args.push(m.to_string());
        }
        if let Some(ref sid) = ctx.external_session_id {
            if !sid.trim().is_empty() {
                args.push("--resume".to_string());
                args.push(sid.clone());
            }
        }
        if let Some(mcp_cfg) = claude_mcp_config_json(ctx) {
            args.push("--mcp-config".to_string());
            args.push(mcp_cfg);
        }
        for extra in &config.extra_args {
            if !extra.contains("{prompt}") && !extra.contains("{model}") {
                args.push(extra.clone());
            }
        }
        args.push(prompt.to_string());
        args
    }

    fn build_codex_args(
        config: &ProviderConfig,
        ctx: &ExecutionContext,
        prompt: &str,
        model: Option<&str>,
        cwd: &str,
        desktop_mcp_url: Option<&str>,
    ) -> Vec<String> {
        let mut args = vec![
            "exec".to_string(),
            "--json".to_string(),
            "--skip-git-repo-check".to_string(),
            "-C".to_string(),
            cwd.to_string(),
        ];
        match ctx.execution_mode {
            ExecutionMode::Auto => {
                args.push("--dangerously-bypass-approvals-and-sandbox".to_string());
            }
            ExecutionMode::Plan => {
                args.push("-s".to_string());
                args.push("read-only".to_string());
            }
            ExecutionMode::Default | ExecutionMode::AcceptEdits => {
                args.push("-s".to_string());
                args.push("workspace-write".to_string());
            }
        }
        if let Some(m) = model {
            args.push("-m".to_string());
            args.push(m.to_string());
        }
        if let Some(mcp_url) = desktop_mcp_url {
            args.push("-c".to_string());
            args.push(format!("mcp_servers.avi_desktop.url=\"{mcp_url}\""));
        }
        for extra in &config.extra_args {
            if !extra.contains("{prompt}") && !extra.contains("{model}") {
                args.push(extra.clone());
            }
        }
        args.push(prompt.to_string());
        args
    }

    async fn fetch_anthropic_models(config: &ProviderConfig) -> Vec<ModelInfo> {
        let key = std::env::var("ANTHROPIC_API_KEY")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| config.env_vars.get("ANTHROPIC_API_KEY").cloned())
            .or_else(|| {
                SecretStore::get_secret("provider:claude-api")
                    .ok()
                    .flatten()
            });
        let Some(api_key) = key else {
            return Vec::new();
        };
        let Ok(client) = build_client() else {
            return Vec::new();
        };
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        let Ok(key_val) = HeaderValue::from_str(&api_key) else {
            return Vec::new();
        };
        headers.insert(HeaderName::from_static("x-api-key"), key_val);
        headers.insert(
            HeaderName::from_static("anthropic-version"),
            HeaderValue::from_static("2023-06-01"),
        );
        let Ok(raw_resp) = timeout(
            Duration::from_secs(6),
            client
                .get("https://api.anthropic.com/v1/models")
                .headers(headers)
                .send(),
        )
        .await
        else {
            return Vec::new();
        };
        let Ok(ok_resp) = raw_resp else {
            return Vec::new();
        };
        let Ok(resp) = ensure_success(ok_resp).await else {
            return Vec::new();
        };
        let Ok(body) = resp.json::<Value>().await else {
            return Vec::new();
        };
        body.get("data")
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
                            context_window: Some(200_000),
                            supports_vision: true,
                            supports_tools: true,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[async_trait]
impl AiConnector for CustomCliConnector {
    fn capabilities(&self, config: &ProviderConfig) -> ProviderCapabilities {
        let managed = matches!(
            config.kind,
            ProviderKind::ClaudeCode | ProviderKind::CodexCli
        );
        ProviderCapabilities {
            streaming: true,
            vision: false,
            tools: true,
            sessions: config.kind == ProviderKind::ClaudeCode,
            model_discovery: managed,
            permissions: false,
            working_directory: true,
        }
    }

    async fn probe(&self, config: &ProviderConfig) -> AviResult<ProviderHealth> {
        let Some(binary) = Self::resolve_binary(config) else {
            return Ok(ProviderHealth {
                level: HealthLevel::MissingBinary,
                message: "CLI executable not found".to_string(),
                version: None,
                resolved_path: None,
                auth_methods: Vec::new(),
            });
        };

        let _spawn_permit = crate::process::acquire_spawn_permit().await?;
        let mut cmd = crate::process::tokio_command(&binary);
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let version = timeout(Duration::from_secs(4), cmd.output())
            .await
            .ok()
            .and_then(Result::ok)
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty());

        let resolved_path = Some(binary.to_string_lossy().to_string());

        match config.kind {
            ProviderKind::ClaudeCode => {
                let mut auth_cmd = crate::process::tokio_command(&binary);
                auth_cmd
                    .args(["auth", "status"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                if let Ok(Ok(out)) = timeout(Duration::from_secs(4), auth_cmd.output()).await {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(parsed) = serde_json::from_str::<Value>(stdout.trim()) {
                        let logged_in = parsed
                            .get("loggedIn")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let method = parsed
                            .get("authMethod")
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        if logged_in {
                            return Ok(ProviderHealth {
                                level: HealthLevel::Ready,
                                message: "Claude Code ready".to_string(),
                                version,
                                resolved_path,
                                auth_methods: method.into_iter().collect(),
                            });
                        }
                        return Ok(ProviderHealth {
                            level: HealthLevel::AuthRequired,
                            message: "Run `claude auth login` to sign in".to_string(),
                            version,
                            resolved_path,
                            auth_methods: Vec::new(),
                        });
                    }
                }
            }
            ProviderKind::CodexCli => {
                let has_auth_file = codex_home_dir()
                    .map(|dir| dir.join("auth.json"))
                    .and_then(|p| std::fs::metadata(p).ok())
                    .map(|m| m.len() > 2)
                    .unwrap_or(false);
                let has_env_key = std::env::var("OPENAI_API_KEY")
                    .ok()
                    .filter(|v| !v.trim().is_empty())
                    .is_some()
                    || config
                        .env_vars
                        .get("OPENAI_API_KEY")
                        .map(|v| !v.trim().is_empty())
                        .unwrap_or(false);
                if !has_auth_file && !has_env_key {
                    return Ok(ProviderHealth {
                        level: HealthLevel::AuthRequired,
                        message: "Run `codex login` or set OPENAI_API_KEY".to_string(),
                        version,
                        resolved_path,
                        auth_methods: Vec::new(),
                    });
                }
                return Ok(ProviderHealth {
                    level: HealthLevel::Ready,
                    message: "Codex CLI ready".to_string(),
                    version,
                    resolved_path,
                    auth_methods: if has_auth_file {
                        vec!["codex_auth".to_string()]
                    } else {
                        vec!["api_key".to_string()]
                    },
                });
            }
            _ => {}
        }

        Ok(ProviderHealth {
            level: HealthLevel::Ready,
            message: "Executable found".to_string(),
            version,
            resolved_path,
            auth_methods: Vec::new(),
        })
    }

    async fn discover_models(&self, config: &ProviderConfig) -> AviResult<Vec<ModelInfo>> {
        match config.kind {
            ProviderKind::CodexCli => {
                let cached = codex_home_dir()
                    .map(|dir| dir.join("models_cache.json"))
                    .and_then(|path| std::fs::read_to_string(path).ok())
                    .map(|raw| parse_codex_models_json(&raw))
                    .unwrap_or_default();
                Ok(merge_unique_models(cached, &config.models))
            }
            ProviderKind::ClaudeCode => {
                let mut found = Vec::new();
                if let Some(settings_path) = claude_home_dir().map(|dir| dir.join("settings.json"))
                {
                    if let Ok(raw) = std::fs::read_to_string(settings_path) {
                        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                            if let Some(model_id) = val
                                .get("model")
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                            {
                                found.push(ModelInfo {
                                    id: model_id.to_string(),
                                    name: model_id.to_string(),
                                    context_window: Some(200_000),
                                    supports_vision: true,
                                    supports_tools: true,
                                });
                            }
                        }
                    }
                }
                let live = Self::fetch_anthropic_models(config).await;
                found = merge_unique_models(found, &live);
                Ok(merge_unique_models(found, &config.models))
            }
            _ => Ok(config.models.clone()),
        }
    }

    async fn run_turn(
        &self,
        config: &ProviderConfig,
        ctx: ExecutionContext,
    ) -> AviResult<TurnOutcome> {
        let binary = Self::resolve_binary(config).ok_or_else(|| {
            AviError::NotFound(format!("Executable not found for {}", config.name))
        })?;
        let cwd = require_valid_project_dir(ctx.project_dir.as_deref())?;
        let cwd_str = cwd.to_string_lossy().to_string();
        let desktop_mcp_url = ctx
            .mcp_servers
            .iter()
            .find(|m| m.enabled && m.id == "avi-desktop")
            .and_then(|m| m.url.clone());

        let prompt_text = build_cli_prompt(&ctx, config);
        let model = ctx
            .model_id
            .as_deref()
            .or(config.default_model.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let args = match config.kind {
            ProviderKind::ClaudeCode => Self::build_claude_args(config, &ctx, &prompt_text, model),
            ProviderKind::CodexCli => Self::build_codex_args(
                config,
                &ctx,
                &prompt_text,
                model,
                &cwd_str,
                desktop_mcp_url.as_deref(),
            ),
            _ => Self::build_custom_args(config, &prompt_text, model, &cwd_str),
        };

        let _spawn_permit = crate::process::acquire_spawn_permit().await?;
        let mut cmd = crate::process::tokio_command(&binary);
        cmd.args(&args)
            .current_dir(&cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(ref mcp_url) = desktop_mcp_url {
            cmd.env("AVI_DESKTOP_MCP_URL", mcp_url);
        }
        for (k, v) in &config.env_vars {
            cmd.env(k, v);
        }

        ctx.emit(StreamEvent::StateChanged {
            task_id: ctx.task_id.clone(),
            state: AppStateKind::Thinking,
            label: Some(format!("Running {}", config.name)),
        });

        let mut child = cmd
            .spawn()
            .map_err(|e| AviError::Provider(format!("Failed to start {}: {e}", config.name)))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AviError::Provider("Missing stdout".to_string()))?;
        let stderr = child.stderr.take();
        let stderr_task = tokio::spawn(async move {
            let mut buf = String::new();
            if let Some(mut err_stream) = stderr {
                let _ = err_stream.read_to_string(&mut buf).await;
            }
            buf
        });

        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let mut full_text = String::new();
        let mut fallback_text = String::new();
        let mut full_thinking = String::new();
        let mut recorded_tools: Vec<ToolActivity> = Vec::new();
        let mut usage: Option<TurnUsage> = None;
        let mut external_session_id = ctx.external_session_id.clone();
        let mut stream_error: Option<String> = None;
        let mut reasoning_seen: HashMap<String, usize> = HashMap::new();
        let mut agent_msg_seen: HashMap<String, usize> = HashMap::new();

        loop {
            line.clear();
            tokio::select! {
                _ = ctx.cancel_token.cancelled() => {
                    let _ = child.kill().await;
                    stderr_task.abort();
                    return Err(AviError::Cancelled);
                }
                res = reader.read_line(&mut line) => {
                    let n = res?;
                    if n == 0 {
                        break;
                    }
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }

                    match config.kind {
                        ProviderKind::ClaudeCode => {
                            let Ok(ev) = serde_json::from_str::<Value>(trimmed) else {
                                continue;
                            };
                            let ev_type = ev.get("type").and_then(Value::as_str).unwrap_or("");
                            match ev_type {
                                "system" => {
                                    if let Some(sid) = ev.get("session_id").and_then(Value::as_str) {
                                        external_session_id = Some(sid.to_string());
                                        ctx.emit(StreamEvent::SessionBound {
                                            conversation_id: ctx.conversation_id.clone(),
                                            external_session_id: sid.to_string(),
                                        });
                                    }
                                }
                                "stream_event" => {
                                    if let Some(delta) = ev.pointer("/event/delta") {
                                        let d_type = delta.get("type").and_then(Value::as_str).unwrap_or("");
                                        if d_type == "text_delta" {
                                            if let Some(text) = delta.get("text").and_then(Value::as_str) {
                                                if !text.is_empty() {
                                                    full_text.push_str(text);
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
                                        } else if d_type == "thinking_delta" {
                                            if let Some(thinking) = delta.get("thinking").and_then(Value::as_str) {
                                                if !thinking.is_empty() {
                                                    full_thinking.push_str(thinking);
                                                    ctx.emit(StreamEvent::ThoughtDelta {
                                                        task_id: ctx.task_id.clone(),
                                                        delta: thinking.to_string(),
                                                    });
                                                }
                                            }
                                        }
                                    }
                                }
                                "assistant" => {
                                    if let Some(blocks) = ev.pointer("/message/content").and_then(Value::as_array) {
                                        for block in blocks {
                                            match block.get("type").and_then(Value::as_str).unwrap_or("") {
                                                "text" => {
                                                    if let Some(text) = block.get("text").and_then(Value::as_str) {
                                                        fallback_text.push_str(text);
                                                    }
                                                }
                                                "tool_use" => {
                                                    let id = block
                                                        .get("id")
                                                        .and_then(Value::as_str)
                                                        .unwrap_or("tool")
                                                        .to_string();
                                                    let name = block
                                                        .get("name")
                                                        .and_then(Value::as_str)
                                                        .unwrap_or("tool")
                                                        .to_string();
                                                    let input_preview = block
                                                        .get("input")
                                                        .map(|v| crate::safety::redact_tool_summary(&name, &v.to_string()));
                                                    upsert_tool_activity(
                                                        &mut recorded_tools,
                                                        ToolActivity {
                                                            id,
                                                            name: name.clone(),
                                                            title: name,
                                                            kind: "tool".to_string(),
                                                            status: "running".to_string(),
                                                            input_preview,
                                                            output_preview: None,
                                                        },
                                                        &ctx,
                                                    );
                                                }
                                                _ => {}
                                            }
                                        }
                                    }
                                }
                                "user" => {
                                    if let Some(blocks) = ev.pointer("/message/content").and_then(Value::as_array) {
                                        for block in blocks {
                                            if block.get("type").and_then(Value::as_str) == Some("tool_result") {
                                                let Some(tool_id) = block.get("tool_use_id").and_then(Value::as_str) else {
                                                    continue;
                                                };
                                                let is_err = block
                                                    .get("is_error")
                                                    .and_then(Value::as_bool)
                                                    .unwrap_or(false);
                                                let tool_name_for_redact = recorded_tools
                                                    .iter()
                                                    .find(|t| t.id == tool_id)
                                                    .map(|t| t.name.as_str())
                                                    .unwrap_or("tool");
                                                let out_text = block
                                                    .get("content")
                                                    .and_then(Value::as_str)
                                                    .map(|s| crate::safety::redact_tool_summary(tool_name_for_redact, s));
                                                if let Some(existing) = recorded_tools.iter_mut().find(|t| t.id == tool_id) {
                                                    existing.status = if is_err { "failed" } else { "completed" }.to_string();
                                                    existing.output_preview = out_text;
                                                    let updated = existing.clone();
                                                    ctx.emit(StreamEvent::ToolCall {
                                                        task_id: ctx.task_id.clone(),
                                                        tool: updated,
                                                    });
                                                }
                                            }
                                        }
                                    }
                                }
                                "result" => {
                                    if let Some(sid) = ev.get("session_id").and_then(Value::as_str) {
                                        external_session_id = Some(sid.to_string());
                                    }
                                    if let Some(u) = ev.get("usage") {
                                        let input_tokens = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                                        let output_tokens = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
                                        let parsed_usage = TurnUsage {
                                            input_tokens,
                                            output_tokens,
                                            total_tokens: input_tokens + output_tokens,
                                            context_used: None,
                                            context_limit: None,
                                        };
                                        usage = Some(parsed_usage.clone());
                                        ctx.emit(StreamEvent::Usage {
                                            task_id: ctx.task_id.clone(),
                                            usage: parsed_usage,
                                        });
                                    }
                                    let is_err = ev.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                                    let res_str = ev
                                        .get("result")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    if is_err {
                                        stream_error = Some(if res_str.is_empty() {
                                            "Claude Code failed".to_string()
                                        } else {
                                            res_str
                                        });
                                    } else if full_text.is_empty() && !res_str.is_empty() {
                                        full_text.push_str(&res_str);
                                        ctx.emit(StreamEvent::TextDelta {
                                            task_id: ctx.task_id.clone(),
                                            delta: res_str,
                                        });
                                    }
                                }
                                _ => {}
                            }
                        }
                        ProviderKind::CodexCli => {
                            let Ok(ev) = serde_json::from_str::<Value>(trimmed) else {
                                continue;
                            };
                            let ev_type = ev.get("type").and_then(Value::as_str).unwrap_or("");
                            match ev_type {
                                "thread.started" => {
                                    if let Some(tid) = ev.get("thread_id").and_then(Value::as_str) {
                                        external_session_id = Some(tid.to_string());
                                        ctx.emit(StreamEvent::SessionBound {
                                            conversation_id: ctx.conversation_id.clone(),
                                            external_session_id: tid.to_string(),
                                        });
                                    }
                                }
                                "turn.started" => {
                                    ctx.emit(StreamEvent::StateChanged {
                                        task_id: ctx.task_id.clone(),
                                        state: AppStateKind::Thinking,
                                        label: Some("Thinking".to_string()),
                                    });
                                }
                                "item.started" | "item.updated" | "item.completed" => {
                                    let Some(item) = ev.get("item") else {
                                        continue;
                                    };
                                    let item_id = item
                                        .get("id")
                                        .and_then(Value::as_str)
                                        .unwrap_or("item")
                                        .to_string();
                                    let item_type = item.get("type").and_then(Value::as_str).unwrap_or("");
                                    let completed = ev_type == "item.completed";
                                    match item_type {
                                        "agent_message" => {
                                            if let Some(text) = item.get("text").and_then(Value::as_str) {
                                                let seen_opt = agent_msg_seen.get(&item_id).copied();
                                                if seen_opt.is_none() && !full_text.is_empty() && !text.is_empty() {
                                                    full_text.push_str("\n\n");
                                                    ctx.emit(StreamEvent::TextDelta {
                                                        task_id: ctx.task_id.clone(),
                                                        delta: "\n\n".to_string(),
                                                    });
                                                }
                                                let seen = seen_opt.unwrap_or(0);
                                                if text.len() > seen && text.is_char_boundary(seen) {
                                                    let delta = &text[seen..];
                                                    agent_msg_seen.insert(item_id, text.len());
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
                                        "reasoning" => {
                                            if let Some(text) = item.get("text").and_then(Value::as_str) {
                                                let seen = reasoning_seen.get(&item_id).copied().unwrap_or(0);
                                                if text.len() > seen && text.is_char_boundary(seen) {
                                                    let delta = &text[seen..];
                                                    reasoning_seen.insert(item_id, text.len());
                                                    full_thinking.push_str(delta);
                                                    ctx.emit(StreamEvent::ThoughtDelta {
                                                        task_id: ctx.task_id.clone(),
                                                        delta: delta.to_string(),
                                                    });
                                                }
                                            }
                                        }
                                        "command_execution" => {
                                            let cmd_str = item
                                                .get("command")
                                                .and_then(Value::as_str)
                                                .unwrap_or("command");
                                            let status_raw = item
                                                .get("status")
                                                .and_then(Value::as_str)
                                                .unwrap_or(if completed { "completed" } else { "running" });
                                            let exit_code = item.get("exit_code").and_then(Value::as_i64);
                                            let status = if status_raw == "failed" || exit_code.is_some_and(|c| c != 0) {
                                                "failed"
                                            } else if completed || status_raw == "completed" {
                                                "completed"
                                            } else {
                                                "running"
                                            };
                                            let out_preview = item
                                                .get("aggregated_output")
                                                .and_then(Value::as_str)
                                                .filter(|s| !s.is_empty())
                                                .map(|s| crate::safety::redact_tool_summary("command", s));
                                            upsert_tool_activity(
                                                &mut recorded_tools,
                                                ToolActivity {
                                                    id: item_id,
                                                    name: "command".to_string(),
                                                    title: cmd_str.to_string(),
                                                    kind: "execute".to_string(),
                                                    status: status.to_string(),
                                                    input_preview: Some(crate::safety::redact_tool_summary("command", cmd_str)),
                                                    output_preview: out_preview,
                                                },
                                                &ctx,
                                            );
                                        }
                                        "mcp_tool_call" => {
                                            let server = item.get("server").and_then(Value::as_str).unwrap_or("mcp");
                                            let tool = item.get("tool").and_then(Value::as_str).unwrap_or("tool");
                                            let status = if completed {
                                                if item.get("error").is_some_and(|e| !e.is_null()) {
                                                    "failed"
                                                } else {
                                                    "completed"
                                                }
                                            } else {
                                                "running"
                                            };
                                            upsert_tool_activity(
                                                &mut recorded_tools,
                                                ToolActivity {
                                                    id: item_id,
                                                    name: tool.to_string(),
                                                    title: format!("{server}: {tool}"),
                                                    kind: "mcp".to_string(),
                                                    status: status.to_string(),
                                                    input_preview: item
                                                        .get("arguments")
                                                        .map(|v| crate::safety::redact_tool_summary(tool, &v.to_string())),
                                                    output_preview: item
                                                        .get("result")
                                                        .map(|v| crate::safety::redact_tool_summary(tool, &v.to_string())),
                                                },
                                                &ctx,
                                            );
                                        }
                                        "file_change" => {
                                            upsert_tool_activity(
                                                &mut recorded_tools,
                                                ToolActivity {
                                                    id: item_id,
                                                    name: "file_change".to_string(),
                                                    title: "File edit".to_string(),
                                                    kind: "edit".to_string(),
                                                    status: if completed { "completed" } else { "running" }.to_string(),
                                                    input_preview: None,
                                                    output_preview: item
                                                        .get("changes")
                                                        .map(|v| crate::safety::redact_tool_summary("file_change", &v.to_string())),
                                                },
                                                &ctx,
                                            );
                                        }
                                        _ => {}
                                    }
                                }
                                "turn.completed" => {
                                    if let Some(u) = ev.get("usage") {
                                        let input_tokens = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                                        let output_tokens = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
                                        let parsed_usage = TurnUsage {
                                            input_tokens,
                                            output_tokens,
                                            total_tokens: input_tokens + output_tokens,
                                            context_used: None,
                                            context_limit: None,
                                        };
                                        usage = Some(parsed_usage.clone());
                                        ctx.emit(StreamEvent::Usage {
                                            task_id: ctx.task_id.clone(),
                                            usage: parsed_usage,
                                        });
                                    }
                                }
                                "error" | "turn.failed" => {
                                    if let Some(msg) = ev
                                        .get("message")
                                        .or_else(|| ev.pointer("/error/message"))
                                        .and_then(Value::as_str)
                                    {
                                        stream_error = Some(msg.to_string());
                                    }
                                }
                                _ => {}
                            }
                        }
                        _ => {
                            full_text.push_str(&line);
                            ctx.emit(StreamEvent::TextDelta {
                                task_id: ctx.task_id.clone(),
                                delta: line.clone(),
                            });
                        }
                    }
                }
            }
        }

        if full_text.is_empty() && !fallback_text.is_empty() {
            full_text = fallback_text;
            ctx.emit(StreamEvent::TextDelta {
                task_id: ctx.task_id.clone(),
                delta: full_text.clone(),
            });
        }

        let status = child.wait().await?;
        let stderr_text = stderr_task.await.unwrap_or_default();

        if let Some(err) = stream_error {
            if full_text.is_empty() {
                return Err(AviError::Provider(err));
            }
        }

        if !status.success() && full_text.is_empty() {
            let detail = stderr_text.trim();
            return Err(AviError::Provider(if detail.is_empty() {
                format!("{} exited with status {status}", config.name)
            } else {
                format!(
                    "{}: {}",
                    config.name,
                    detail.chars().take(320).collect::<String>()
                )
            }));
        }

        Ok(TurnOutcome {
            text: full_text,
            thinking: (!full_thinking.trim().is_empty()).then_some(full_thinking),
            tools: recorded_tools,
            usage,
            external_session_id,
        })
    }
}
