use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppStateKind {
    Idle,
    Listening,
    Thinking,
    Executing,
    AwaitingApproval,
    Completed,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorCategory {
    ApiProvider,
    LocalCliAgent,
    ExternalToolMcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    AgyCli,
    OpenAi,
    Gemini,
    OpenAiCompatible,
    ClaudeApi,
    ClaudeCode,
    CodexCli,
    Ollama,
    CustomCli,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub context_window: Option<u64>,
    pub supports_vision: bool,
    pub supports_tools: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub vision: bool,
    pub tools: bool,
    pub sessions: bool,
    pub model_discovery: bool,
    pub permissions: bool,
    pub working_directory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub kind: ProviderKind,
    pub category: ConnectorCategory,
    pub enabled: bool,
    pub base_url: Option<String>,
    pub executable_path: Option<String>,
    pub default_model: Option<String>,
    pub models: Vec<ModelInfo>,
    pub extra_args: Vec<String>,
    pub custom_headers: HashMap<String, String>,
    pub env_vars: HashMap<String, String>,
    pub use_acp: bool,
    pub sandbox: bool,
    pub requires_api_key: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: ProviderKind::CustomCli,
            category: ConnectorCategory::LocalCliAgent,
            enabled: false,
            base_url: None,
            executable_path: None,
            default_model: None,
            models: Vec::new(),
            extra_args: Vec::new(),
            custom_headers: HashMap::new(),
            env_vars: HashMap::new(),
            use_acp: false,
            sandbox: false,
            requires_api_key: false,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub config: ProviderConfig,
    pub capabilities: ProviderCapabilities,
    pub has_secret: bool,
    pub status: ProviderHealth,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthLevel {
    Ready,
    MissingBinary,
    MissingApiKey,
    AuthRequired,
    Disabled,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderHealth {
    pub level: HealthLevel,
    pub message: String,
    pub version: Option<String>,
    pub resolved_path: Option<String>,
    pub auth_methods: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerConfig {
    pub id: String,
    pub name: String,
    pub transport: McpTransport,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub env_vars: HashMap<String, String>,
    pub enabled: bool,
    pub tools: Vec<McpToolInfo>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpTransport {
    Stdio,
    Http,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpToolInfo {
    pub name: String,
    pub description: Option<String>,
    pub input_schema: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrbPositionPreset {
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    Default,
    AcceptEdits,
    Auto,
    Plan,
}

impl ExecutionMode {
    pub fn as_acp_mode(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::AcceptEdits => "accept-edits",
            Self::Auto => "auto",
            Self::Plan => "plan",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CursorCompanionSettings {
    pub enabled: bool,
    pub follow_cursor: bool,
    pub allow_autonomous_roaming: bool,
    pub preset: OrbPositionPreset,
    pub offset_x: f64,
    pub offset_y: f64,
    pub smoothing: f64,
    pub trail_enabled: bool,
    pub orb_scale: f64,
}

impl Default for CursorCompanionSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            follow_cursor: true,
            allow_autonomous_roaming: true,
            preset: OrbPositionPreset::BottomRight,
            offset_x: 24.0,
            offset_y: 22.0,
            smoothing: 0.24,
            trail_enabled: true,
            orb_scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutSettings {
    pub toggle_command: String,
    pub toggle_annotate: String,
    pub toggle_orb: String,
    #[serde(default = "default_speech_shortcut")]
    pub toggle_speech: String,
    #[serde(default = "default_quick_chat_shortcut")]
    pub toggle_quick_chat: String,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            toggle_command: "Alt+Space".to_string(),
            toggle_annotate: "Alt+Shift+A".to_string(),
            toggle_orb: "Alt+Shift+O".to_string(),
            toggle_speech: default_speech_shortcut(),
            toggle_quick_chat: default_quick_chat_shortcut(),
        }
    }
}

fn default_speech_shortcut() -> String {
    "Alt+Shift+V".to_string()
}

fn default_quick_chat_shortcut() -> String {
    "Alt+Shift+Space".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickChatAnchorSide {
    Right,
    Left,
    Top,
    Bottom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickChatPlacement {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub anchor_side: QuickChatAnchorSide,
    pub display_id: String,
    pub scale_factor: f64,
}

fn default_accent_color() -> String {
    "#0A84FF".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceSettings {
    pub input_enabled: bool,
    pub spoken_responses: bool,
    pub language: String,
    pub rate: f64,
    pub voice_name: Option<String>,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            input_enabled: true,
            spoken_responses: false,
            language: crate::platform::detect_system_locale(),
            rate: 1.0,
            voice_name: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PrivacySettings {
    pub allow_screen_context: bool,
    pub allow_clipboard_context: bool,
    pub allow_window_orchestration: bool,
    pub require_approval_for_actions: bool,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self {
            allow_screen_context: true,
            allow_clipboard_context: true,
            allow_window_orchestration: true,
            require_approval_for_actions: true,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    #[serde(default = "default_true")]
    pub auto_check: bool,
    #[serde(default)]
    pub repository: Option<String>,
    #[serde(default)]
    pub skipped_version: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            repository: None,
            skipped_version: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub repository: Option<String>,
    pub release_url: Option<String>,
    pub release_notes: Option<String>,
    pub published_at: Option<String>,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
    pub platform: String,
    pub arch: String,
    pub status: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub stage: String,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub active_provider_id: String,
    pub active_model_id: Option<String>,
    pub active_project_dir: Option<String>,
    #[serde(default)]
    pub last_conversation_id: Option<String>,
    pub execution_mode: ExecutionMode,
    pub theme: ThemeMode,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    pub glass_opacity: f64,
    pub show_dock_icon: bool,
    pub launch_at_login: bool,
    #[serde(default = "default_true")]
    pub sound_effects: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    pub cursor_companion: CursorCompanionSettings,
    pub shortcuts: ShortcutSettings,
    pub voice: VoiceSettings,
    pub privacy: PrivacySettings,
    #[serde(default)]
    pub updates: UpdateSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            active_provider_id: "agy-cli".to_string(),
            active_model_id: None,
            active_project_dir: None,
            last_conversation_id: None,
            execution_mode: ExecutionMode::Auto,
            theme: ThemeMode::System,
            accent_color: default_accent_color(),
            glass_opacity: 0.86,
            show_dock_icon: false,
            launch_at_login: false,
            sound_effects: true,
            onboarding_completed: false,
            cursor_companion: CursorCompanionSettings::default(),
            shortcuts: ShortcutSettings::default(),
            voice: VoiceSettings::default(),
            privacy: PrivacySettings::default(),
            updates: UpdateSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentInput {
    pub kind: AttachmentKind,
    pub label: String,
    pub text_content: Option<String>,
    pub image_base64: Option<String>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentKind {
    Clipboard,
    ScreenCapture,
    AnnotatedScreen,
    FileText,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolActivity {
    pub id: String,
    pub name: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub input_preview: Option<String>,
    pub output_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub conversation_id: String,
    pub role: MessageRole,
    pub content: String,
    pub thinking: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub tools: Vec<ToolActivity>,
    pub attachments: Vec<AttachmentInput>,
    pub usage: Option<TurnUsage>,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    pub id: String,
    pub title: String,
    pub provider_id: String,
    pub model_id: Option<String>,
    pub project_dir: Option<String>,
    pub external_session_id: Option<String>,
    pub updated_at: String,
    pub message_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub context_used: Option<u64>,
    pub context_limit: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionOption {
    pub option_id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionPrompt {
    pub request_id: String,
    pub task_id: String,
    pub title: String,
    pub tool_name: String,
    pub command_preview: Option<String>,
    pub options: Vec<PermissionOption>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrbBehavior {
    FollowCursor,
    RoamingToTarget,
    Orbiting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrbSnapshot {
    pub state: AppStateKind,
    pub behavior: OrbBehavior,
    pub status_label: Option<String>,
    pub visible: bool,
    pub cursor_x: f64,
    pub cursor_y: f64,
    pub orb_x: f64,
    pub orb_y: f64,
    pub target_x: Option<f64>,
    pub target_y: Option<f64>,
    pub scale: f64,
    pub docked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationKind {
    HighlightRect,
    SpotlightRing,
    ArrowPointer,
    FreehandPath,
    CalloutLabel,
    CardPanel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasAnnotation {
    pub id: String,
    pub kind: AnnotationKind,
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub to_x: Option<f64>,
    pub to_y: Option<f64>,
    pub points: Vec<Point2D>,
    pub label: Option<String>,
    pub step_number: Option<u32>,
    pub color: String,
    pub expires_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerativeAction {
    #[serde(rename = "do")]
    pub action_do: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarDatum {
    pub label: String,
    pub value: f64,
    #[serde(default)]
    pub tone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlotSeries {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub tone: Option<String>,
    pub points: Vec<Point2D>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlotDot {
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowNode {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub tone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowLink {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEvent {
    pub when: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuizQuestion {
    pub text: String,
    pub options: Vec<String>,
    pub answer: String,
    #[serde(default)]
    pub explain: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MathStep {
    pub expr: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GenerativeBlock {
    Note {
        text: String,
        #[serde(default)]
        tone: Option<String>,
    },
    List {
        items: Vec<String>,
        #[serde(default)]
        ordered: bool,
        #[serde(default)]
        checkable: bool,
    },
    Bars {
        bars: Vec<BarDatum>,
        #[serde(default)]
        unit: Option<String>,
    },
    Graph {
        #[serde(default)]
        plots: Vec<PlotSeries>,
        #[serde(default)]
        dots: Vec<PlotDot>,
        #[serde(default, rename = "xLabel")]
        x_label: Option<String>,
        #[serde(default, rename = "yLabel")]
        y_label: Option<String>,
    },
    Flow {
        nodes: Vec<FlowNode>,
        #[serde(default)]
        links: Vec<FlowLink>,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Timeline {
        events: Vec<TimelineEvent>,
    },
    Quiz {
        questions: Vec<QuizQuestion>,
    },
    Math {
        steps: Vec<MathStep>,
    },
    Button {
        label: String,
        action: GenerativeAction,
    },
    Html {
        html: String,
        #[serde(default)]
        height: Option<f64>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerativeCard {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub display_id: Option<String>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub expanded: bool,
    pub tone: String,
    pub blocks: Vec<GenerativeBlock>,
    pub expires_at_ms: Option<u64>,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskTrailStep {
    pub id: String,
    pub label: String,
    pub status: String,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskTrail {
    pub title: String,
    pub steps: Vec<TaskTrailStep>,
    pub done: bool,
    pub expires_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasSnapshot {
    pub interactive: bool,
    #[serde(default)]
    pub display_id: Option<String>,
    pub display_x: f64,
    pub display_y: f64,
    pub display_width: f64,
    pub display_height: f64,
    #[serde(default)]
    pub safe_top: f64,
    #[serde(default)]
    pub safe_right: f64,
    #[serde(default)]
    pub safe_bottom: f64,
    #[serde(default)]
    pub safe_left: f64,
    #[serde(default)]
    pub corner_radius: f64,
    pub annotations: Vec<CanvasAnnotation>,
    #[serde(default)]
    pub trail_points: Vec<Point2D>,
    #[serde(default)]
    pub cards: Vec<GenerativeCard>,
    #[serde(default)]
    pub task_trail: Option<TaskTrail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub visible_x: f64,
    pub visible_y: f64,
    pub visible_width: f64,
    pub visible_height: f64,
    #[serde(default)]
    pub safe_top: f64,
    #[serde(default)]
    pub safe_right: f64,
    #[serde(default)]
    pub safe_bottom: f64,
    #[serde(default)]
    pub safe_left: f64,
    #[serde(default)]
    pub corner_radius: f64,
    pub scale_factor: f64,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopWindowInfo {
    pub window_id: u32,
    pub owner_name: String,
    pub title: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub layer: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenTextRegion {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserTabInfo {
    pub app_name: String,
    pub window_index: u32,
    pub tab_index: u32,
    pub title: String,
    pub url: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenInspection {
    pub window: Option<DesktopWindowInfo>,
    pub visible_text: Vec<ScreenTextRegion>,
    pub browser_tabs: Vec<BrowserTabInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_base64: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionAuditStatus {
    pub screen_recording: bool,
    pub accessibility: bool,
    pub microphone: bool,
    pub keychain_available: bool,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLogEntry {
    pub id: String,
    pub category: String,
    pub summary: String,
    pub detail: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTaskInfo {
    pub task_id: String,
    pub conversation_id: String,
    pub provider_id: String,
    pub model_id: Option<String>,
    pub started_at: String,
    pub state: AppStateKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    Started {
        task_id: String,
        conversation_id: String,
        message_id: String,
    },
    StateChanged {
        task_id: String,
        state: AppStateKind,
        label: Option<String>,
    },
    TextDelta {
        task_id: String,
        delta: String,
    },
    ThoughtDelta {
        task_id: String,
        delta: String,
    },
    ToolCall {
        task_id: String,
        tool: ToolActivity,
    },
    PermissionRequest {
        task_id: String,
        prompt: PermissionPrompt,
    },
    Usage {
        task_id: String,
        usage: TurnUsage,
    },
    SessionBound {
        conversation_id: String,
        external_session_id: String,
    },
    TitleUpdated {
        conversation_id: String,
        title: String,
    },
    Completed {
        task_id: String,
        conversation_id: String,
        message: ChatMessage,
    },
    Cancelled {
        task_id: String,
        conversation_id: String,
    },
    SteerApplied {
        task_id: String,
        conversation_id: String,
        mode: SteerMode,
        text: String,
    },
    Error {
        task_id: String,
        conversation_id: String,
        error: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SteerMode {
    Inject,
    Redirect,
    Cancel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteerDirective {
    pub task_id: String,
    pub mode: SteerMode,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteerAck {
    pub task_id: String,
    pub mode: SteerMode,
    pub accepted: bool,
    pub queued_count: usize,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunPromptRequest {
    pub conversation_id: Option<String>,
    pub prompt: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub project_dir: Option<String>,
    pub execution_mode: Option<ExecutionMode>,
    pub attachments: Vec<AttachmentInput>,
}
