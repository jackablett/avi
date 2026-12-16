pub mod agy;
pub mod claude;
pub mod custom_cli;
pub mod gemini;
pub mod http_shared;
pub mod mcp;
pub mod openai_compat;

use crate::error::{AviError, AviResult};
use crate::models::{
    AttachmentInput, AttachmentKind, ChatMessage, ExecutionMode, McpServerConfig, ModelInfo,
    PermissionOption, PermissionPrompt, ProviderCapabilities, ProviderConfig, ProviderHealth,
    ProviderKind, StreamEvent, ToolActivity, TurnUsage,
};
use async_trait::async_trait;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

#[derive(Default)]
pub struct PermissionBroker {
    pending: Mutex<HashMap<String, oneshot::Sender<String>>>,
}

impl PermissionBroker {
    pub fn new() -> Self {
        Self {
            pending: Mutex::new(HashMap::new()),
        }
    }

    pub fn register(&self, request_id: String) -> oneshot::Receiver<String> {
        let (tx, rx) = oneshot::channel();
        if let Ok(mut map) = self.pending.lock() {
            map.insert(request_id, tx);
        }
        rx
    }

    pub fn resolve(&self, request_id: &str, option_id: String) -> bool {
        if let Ok(mut map) = self.pending.lock() {
            if let Some(tx) = map.remove(request_id) {
                return tx.send(option_id).is_ok();
            }
        }
        false
    }

    pub fn cancel_all(&self) {
        if let Ok(mut map) = self.pending.lock() {
            map.clear();
        }
    }
}

pub struct ExecutionContext {
    pub task_id: String,
    pub conversation_id: String,
    pub prompt: String,
    pub history: Vec<ChatMessage>,
    pub model_id: Option<String>,
    pub project_dir: Option<String>,
    pub execution_mode: ExecutionMode,
    pub attachments: Vec<AttachmentInput>,
    pub mcp_servers: Vec<McpServerConfig>,
    pub external_session_id: Option<String>,
    pub event_tx: mpsc::UnboundedSender<StreamEvent>,
    pub cancel_token: CancellationToken,
    pub permission_broker: Arc<PermissionBroker>,
    pub app_handle: Option<tauri::AppHandle>,
    pub locale: String,
}

pub fn build_global_system_prompt(ctx: &ExecutionContext, config: &ProviderConfig) -> String {
    let os_name = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    let clean_locale = crate::platform::resolve_locale(&ctx.locale);
    let effective_model_id = ctx
        .model_id
        .as_deref()
        .or(config.default_model.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let model_description = match effective_model_id {
        Some(id) => {
            if let Some(info) = config.models.iter().find(|m| m.id == id) {
                let display = info.name.trim();
                if !display.is_empty() && !display.eq_ignore_ascii_case(id) {
                    format!("{display} ({id})")
                } else {
                    id.to_string()
                }
            } else {
                id.to_string()
            }
        }
        None => "provider default model".to_string(),
    };
    let has_desktop_mcp = ctx
        .mcp_servers
        .iter()
        .any(|m| m.enabled && m.id == "avi-desktop");

    let mut prompt = format!(
        "[Global Companion Identity & Runtime Context]\n\
You are avi. (tagline: \"Always within reach.\"), a native desktop AI companion created by Jack Ablett.\n\
- Identity rule: Always refer to yourself as avi. (never introduce yourself under an underlying CLI, IDE, or upstream assistant name).\n\
- Active runtime: provider=\"{}\" ({:?}), model=\"{model_description}\", OS={os_name} ({}), locale={clean_locale}.\n\
- When asked who you are, what AI you are, or which model you use, clearly explain that you are avi. running on {model_description} via {}.\n\
- Language rule: Reply in the user's language, defaulting to {clean_locale} when natural or ambiguous, and keep updates concise.\n\
- Tone rule: Write in a warm, natural, genuinely human conversational voice. Use natural contractions and clear everyday phrasing, and avoid stiff corporate filler or robotic sign-offs.",
        config.name,
        config.kind,
        std::env::consts::ARCH,
        config.name,
    );

    if let Some(dir) = ctx
        .project_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        prompt.push_str(&format!("\n- Active workspace directory: {dir}"));
    }

    if has_desktop_mcp {
        prompt.push('\n');
        prompt.push_str(crate::desktop_mcp::companion_tools_hint());
    }

    prompt
}

impl ExecutionContext {
    pub fn emit(&self, event: StreamEvent) {
        let _ = self.event_tx.send(event);
    }

    pub fn request_permission(
        &self,
        request_id: String,
        title: String,
        tool_name: String,
        command_preview: Option<String>,
        options: Vec<PermissionOption>,
    ) -> oneshot::Receiver<String> {
        let rx = self.permission_broker.register(request_id.clone());
        self.emit(StreamEvent::PermissionRequest {
            task_id: self.task_id.clone(),
            prompt: PermissionPrompt {
                request_id,
                task_id: self.task_id.clone(),
                title,
                tool_name,
                command_preview,
                options,
            },
        });
        rx
    }
}

#[derive(Debug, Clone)]
pub struct TurnOutcome {
    pub text: String,
    pub thinking: Option<String>,
    pub tools: Vec<ToolActivity>,
    pub usage: Option<TurnUsage>,
    pub external_session_id: Option<String>,
}

#[async_trait]
pub trait AiConnector: Send + Sync {
    fn capabilities(&self, config: &ProviderConfig) -> ProviderCapabilities;
    async fn probe(&self, config: &ProviderConfig) -> AviResult<ProviderHealth>;
    async fn discover_models(&self, config: &ProviderConfig) -> AviResult<Vec<ModelInfo>>;
    async fn run_turn(
        &self,
        config: &ProviderConfig,
        ctx: ExecutionContext,
    ) -> AviResult<TurnOutcome>;
}

#[derive(Default)]
pub struct ConnectorRegistry {
    agy: agy::AgyConnector,
    openai: openai_compat::OpenAiCompatConnector,
    gemini: gemini::GeminiConnector,
    claude: claude::ClaudeConnector,
    custom_cli: custom_cli::CustomCliConnector,
}

impl ConnectorRegistry {
    pub fn new() -> Self {
        Self {
            agy: agy::AgyConnector::new(),
            openai: openai_compat::OpenAiCompatConnector::new(),
            gemini: gemini::GeminiConnector::new(),
            claude: claude::ClaudeConnector::new(),
            custom_cli: custom_cli::CustomCliConnector::new(),
        }
    }

    pub fn connector_for(&self, kind: ProviderKind) -> &dyn AiConnector {
        match kind {
            ProviderKind::AgyCli => &self.agy,
            ProviderKind::OpenAi | ProviderKind::OpenAiCompatible | ProviderKind::Ollama => {
                &self.openai
            }
            ProviderKind::Gemini => &self.gemini,
            ProviderKind::ClaudeApi => &self.claude,
            ProviderKind::CustomCli | ProviderKind::ClaudeCode | ProviderKind::CodexCli => {
                &self.custom_cli
            }
        }
    }
}

pub fn resolve_executable(
    configured: Option<&str>,
    candidate_names: &[&str],
    extra_dirs: &[&str],
) -> Option<PathBuf> {
    if let Some(custom) = configured.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if let Some(found) = resolve_direct_candidate(&p) {
            return Some(found);
        }
        if let Some(found) = find_in_path(custom, extra_dirs) {
            return Some(found);
        }
        return None;
    }

    for name in candidate_names {
        if let Some(found) = find_in_path(name, extra_dirs) {
            return Some(found);
        }
    }
    None
}

fn resolve_direct_candidate(path: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if path.extension().is_some() {
            return is_executable_file(path).then(|| path.to_path_buf());
        }
        for ext in windows_executable_extensions() {
            let mut candidate = path.as_os_str().to_os_string();
            candidate.push(&ext);
            let candidate_path = PathBuf::from(candidate);
            if is_executable_file(&candidate_path) {
                return Some(candidate_path);
            }
        }
        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        is_executable_file(path).then(|| path.to_path_buf())
    }
}

#[cfg(target_os = "windows")]
fn windows_executable_extensions() -> Vec<String> {
    let mut exts: Vec<String> = vec![".exe".to_string(), ".cmd".to_string(), ".bat".to_string()];
    if let Some(pathext) = std::env::var_os("PATHEXT") {
        for raw in pathext.to_string_lossy().split(';') {
            let trimmed = raw.trim().to_ascii_lowercase();
            if matches!(trimmed.as_str(), ".exe" | ".cmd" | ".bat" | ".com")
                && !exts.iter().any(|existing| existing == &trimmed)
            {
                exts.push(trimmed);
            }
        }
    }
    exts
}

fn find_in_path(binary: &str, extra_dirs: &[&str]) -> Option<PathBuf> {
    let mut search_dirs: Vec<PathBuf> = Vec::new();

    if let Some(path_var) = std::env::var_os("PATH") {
        search_dirs.extend(std::env::split_paths(&path_var));
    }

    if let Some(home) = dirs::home_dir() {
        search_dirs.push(home.join(".local").join("bin"));
        search_dirs.push(home.join(".cargo").join("bin"));
        search_dirs.push(home.join("bin"));
        search_dirs.push(home.join(".npm-global").join("bin"));
        search_dirs.push(home.join(".pnpm-home"));
        search_dirs.push(home.join(".bun").join("bin"));
        search_dirs.push(home.join(".antigravity").join("bin"));
        #[cfg(target_os = "windows")]
        {
            search_dirs.push(home.join("scoop").join("shims"));
            search_dirs.push(home.join(".volta").join("bin"));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            search_dirs.push(PathBuf::from(appdata).join("npm"));
        }
        if let Some(local_app) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            let base = PathBuf::from(local_app);
            search_dirs.push(base.join("Programs"));
            search_dirs.push(base.join("Microsoft").join("WinGet").join("Links"));
            search_dirs.push(base.join("pnpm"));
        }
        for env_key in ["NVM_SYMLINK", "VOLTA_HOME", "FNM_MULTISHELL_PATH"] {
            if let Some(val) = std::env::var_os(env_key).filter(|v| !v.is_empty()) {
                let p = PathBuf::from(val);
                if env_key == "VOLTA_HOME" {
                    search_dirs.push(p.join("bin"));
                } else {
                    search_dirs.push(p);
                }
            }
        }
    }

    for dir in extra_dirs {
        search_dirs.push(PathBuf::from(dir));
    }

    #[cfg(target_os = "macos")]
    {
        search_dirs.push(PathBuf::from("/opt/homebrew/bin"));
        search_dirs.push(PathBuf::from("/usr/local/bin"));
    }

    #[cfg(target_os = "linux")]
    {
        search_dirs.push(PathBuf::from("/usr/local/bin"));
        search_dirs.push(PathBuf::from("/usr/bin"));
        search_dirs.push(PathBuf::from("/snap/bin"));
        search_dirs.push(PathBuf::from("/home/linuxbrew/.linuxbrew/bin"));
    }

    #[cfg(target_os = "windows")]
    let win_exts = windows_executable_extensions();
    #[cfg(target_os = "windows")]
    let binary_has_ext = Path::new(binary).extension().is_some();

    for dir in search_dirs {
        #[cfg(target_os = "windows")]
        {
            if binary_has_ext {
                let candidate = dir.join(binary);
                if is_executable_file(&candidate) {
                    return Some(candidate);
                }
            } else {
                for ext in &win_exts {
                    let with_ext = dir.join(format!("{binary}{ext}"));
                    if is_executable_file(&with_ext) {
                        return Some(with_ext);
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let candidate = dir.join(binary);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
        }
    }

    None
}

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            return meta.permissions().mode() & 0o111 != 0;
        }
        false
    }
    #[cfg(windows)]
    {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "exe" | "cmd" | "bat" | "com"
                )
            })
            .unwrap_or(false)
    }
    #[cfg(not(any(unix, windows)))]
    {
        true
    }
}

pub fn compose_prompt_with_text_attachments(
    prompt: &str,
    attachments: &[AttachmentInput],
) -> String {
    let mut sections = Vec::new();
    for attachment in attachments {
        if let Some(text) = &attachment.text_content {
            if !text.trim().is_empty() {
                let tag = match attachment.kind {
                    AttachmentKind::Clipboard => "Clipboard context",
                    AttachmentKind::FileText => "File context",
                    AttachmentKind::ScreenCapture => "Screen capture note",
                    AttachmentKind::AnnotatedScreen => "Annotated screen note",
                };
                sections.push(format!("[{tag}: {}]\n{text}", attachment.label));
            }
        }
    }
    if sections.is_empty() {
        prompt.to_string()
    } else {
        format!("{}\n\n{}", sections.join("\n\n"), prompt)
    }
}

pub fn require_valid_project_dir(project_dir: Option<&str>) -> AviResult<PathBuf> {
    if let Some(dir) = project_dir.map(str::trim).filter(|s| !s.is_empty()) {
        let path = PathBuf::from(dir);
        if !path.exists() || !path.is_dir() {
            return Err(AviError::NotFound(format!(
                "Project directory does not exist: {dir}"
            )));
        }
        return Ok(path);
    }
    Ok(dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")))
}

pub fn pick_preferred_default_model(kind: ProviderKind, models: &[ModelInfo]) -> Option<String> {
    if models.is_empty() {
        return None;
    }

    let is_non_chat = |id_lower: &str| {
        [
            "embedding",
            "embed",
            "tts",
            "whisper",
            "dall-e",
            "moderation",
            "realtime",
            "transcribe",
            "audio",
            "sora",
            "imagen",
            "veo",
            "aqa",
        ]
        .iter()
        .any(|bad| id_lower.contains(bad))
    };

    let mut best_id: Option<String> = None;
    let mut best_score: i32 = i32::MIN;

    for m in models {
        let id_l = m.id.to_lowercase();
        let name_l = m.name.to_lowercase();
        let combined = format!("{id_l} {name_l}");

        if is_non_chat(&combined) {
            continue;
        }

        let mut score: i32 = 0;
        match kind {
            ProviderKind::AgyCli => {
                if combined.contains("hydrogen") {
                    score += 100;
                }
                if combined.contains("low") {
                    score += 60;
                }
                if combined.contains("flash") || combined.contains("mini") {
                    score += 30;
                }
                if combined.contains("medium") {
                    score += 10;
                }
                if combined.contains("xhigh") || combined.contains("orchestrator") {
                    score -= 20;
                }
            }
            ProviderKind::OpenAi | ProviderKind::OpenAiCompatible => {
                if combined.contains("nano") {
                    score += 90;
                }
                if combined.contains("mini") {
                    score += 80;
                }
                if combined.contains("low") || combined.contains("fast") {
                    score += 50;
                }
                if combined.contains("gpt-5")
                    || combined.contains("gpt-4o")
                    || combined.contains("gpt-4.1")
                {
                    score += 20;
                }
            }
            ProviderKind::Gemini => {
                if combined.contains("flash-lite") {
                    score += 100;
                }
                if combined.contains("flash") {
                    score += 80;
                }
                if combined.contains("low") || combined.contains("lite") {
                    score += 50;
                }
                if combined.contains("pro") {
                    score -= 10;
                }
            }
            ProviderKind::ClaudeApi | ProviderKind::ClaudeCode => {
                if combined.contains("haiku") {
                    score += 100;
                }
                if combined.contains("low") || combined.contains("fast") {
                    score += 50;
                }
                if combined.contains("sonnet") {
                    score += 15;
                }
            }
            ProviderKind::CodexCli => {
                if combined.contains("mini") || combined.contains("spark") {
                    score += 90;
                }
                if combined.contains("low") || combined.contains("fast") {
                    score += 50;
                }
                if combined.contains("codex") {
                    score += 15;
                }
            }
            _ => {
                if combined.contains("low")
                    || combined.contains("mini")
                    || combined.contains("small")
                    || combined.contains("flash")
                    || combined.contains("fast")
                {
                    score += 50;
                }
            }
        }

        if score > best_score {
            best_score = score;
            best_id = Some(m.id.clone());
        }
    }

    best_id.or_else(|| models.first().map(|m| m.id.clone()))
}

pub fn pick_auto_allow_option(
    mode: ExecutionMode,
    tool_name: &str,
    title: &str,
    raw_input: Option<&serde_json::Value>,
    options: &[PermissionOption],
) -> Option<String> {
    match crate::safety::evaluate_permission_request(mode, tool_name, title, raw_input, options) {
        crate::safety::PermissionDecision::Allow(id) => Some(id),
        crate::safety::PermissionDecision::Ask(_)
        | crate::safety::PermissionDecision::Deny(_, _) => None,
    }
}
