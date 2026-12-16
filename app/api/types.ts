export type AppStateKind =
    'idle' | 'listening' | 'thinking' | 'executing' | 'awaiting_approval' | 'completed' | 'error';

export type ConnectorCategory = 'api_provider' | 'local_cli_agent' | 'external_tool_mcp';

export type ProviderKind =
    | 'agy_cli'
    | 'openai'
    | 'gemini'
    | 'open_ai_compatible'
    | 'claude_api'
    | 'claude_code'
    | 'codex_cli'
    | 'ollama'
    | 'custom_cli';

export interface ModelInfo {
    id: string;
    name: string;
    contextWindow: number | null;
    supportsVision: boolean;
    supportsTools: boolean;
}

export interface ProviderCapabilities {
    streaming: boolean;
    vision: boolean;
    tools: boolean;
    sessions: boolean;
    modelDiscovery: boolean;
    permissions: boolean;
    workingDirectory: boolean;
}

export interface ProviderConfig {
    id: string;
    name: string;
    kind: ProviderKind;
    category: ConnectorCategory;
    enabled: boolean;
    baseUrl: string | null;
    executablePath: string | null;
    defaultModel: string | null;
    models: ModelInfo[];
    extraArgs: string[];
    customHeaders: Record<string, string>;
    envVars: Record<string, string>;
    useAcp: boolean;
    sandbox: boolean;
    requiresApiKey: boolean;
    createdAt: string;
    updatedAt: string;
}

export type HealthLevel =
    'ready' | 'missing_binary' | 'missing_api_key' | 'auth_required' | 'disabled' | 'unavailable';

export interface ProviderHealth {
    level: HealthLevel;
    message: string;
    version: string | null;
    resolvedPath: string | null;
    authMethods: string[];
}

export interface ProviderView {
    config: ProviderConfig;
    capabilities: ProviderCapabilities;
    hasSecret: boolean;
    status: ProviderHealth;
}

export type McpTransport = 'stdio' | 'http';

export type JsonValue =
    string | number | boolean | null | JsonValue[] | { [key: string]: JsonValue };

export interface McpToolInfo {
    name: string;
    description: string | null;
    inputSchema: Record<string, JsonValue> | null;
}

export interface McpServerConfig {
    id: string;
    name: string;
    transport: McpTransport;
    command: string | null;
    args: string[];
    url: string | null;
    envVars: Record<string, string>;
    enabled: boolean;
    tools: McpToolInfo[];
    updatedAt: string;
}

export type OrbPositionPreset = 'bottom_right' | 'bottom_left' | 'top_right' | 'top_left';

export type ThemeMode = 'dark' | 'light' | 'system';

export type ExecutionMode = 'default' | 'accept_edits' | 'auto' | 'plan';

export interface CursorCompanionSettings {
    enabled: boolean;
    followCursor: boolean;
    allowAutonomousRoaming: boolean;
    preset: OrbPositionPreset;
    offsetX: number;
    offsetY: number;
    smoothing: number;
    trailEnabled: boolean;
    orbScale: number;
}

export interface ShortcutSettings {
    toggleCommand: string;
    toggleAnnotate: string;
    toggleOrb: string;
    toggleSpeech: string;
    toggleQuickChat: string;
}

export type QuickChatAnchorSide = 'right' | 'left' | 'top' | 'bottom';

export interface QuickChatPlacement {
    x: number;
    y: number;
    width: number;
    height: number;
    anchorSide: QuickChatAnchorSide;
    displayId: string;
    scaleFactor: number;
}

export interface VoiceSettings {
    inputEnabled: boolean;
    spokenResponses: boolean;
    language: string;
    rate: number;
    voiceName: string | null;
}

export interface PrivacySettings {
    allowScreenContext: boolean;
    allowClipboardContext: boolean;
    allowWindowOrchestration: boolean;
    requireApprovalForActions: boolean;
}

export interface UpdateSettings {
    autoCheck: boolean;
    repository: string | null;
    skippedVersion: string | null;
}

export interface AppUpdateInfo {
    currentVersion: string;
    latestVersion: string | null;
    updateAvailable: boolean;
    repository: string | null;
    releaseUrl: string | null;
    releaseNotes: string | null;
    publishedAt: string | null;
    assetName: string | null;
    assetUrl: string | null;
    assetSize: number | null;
    platform: string;
    arch: string;
    status: string;
    message: string | null;
}

export interface UpdateProgressEvent {
    stage: string;
    percent: number;
    message: string;
}

export interface AppSettings {
    activeProviderId: string;
    activeModelId: string | null;
    activeProjectDir: string | null;
    lastConversationId: string | null;
    executionMode: ExecutionMode;
    theme: ThemeMode;
    accentColor: string;
    glassOpacity: number;
    showDockIcon: boolean;
    launchAtLogin: boolean;
    soundEffects: boolean;
    onboardingCompleted: boolean;
    cursorCompanion: CursorCompanionSettings;
    shortcuts: ShortcutSettings;
    voice: VoiceSettings;
    privacy: PrivacySettings;
    updates: UpdateSettings;
}

export type AttachmentKind = 'clipboard' | 'screen_capture' | 'annotated_screen' | 'file_text';

export interface AttachmentInput {
    kind: AttachmentKind;
    label: string;
    textContent: string | null;
    imageBase64: string | null;
    mimeType: string | null;
}

export interface ToolActivity {
    id: string;
    name: string;
    title: string;
    kind: string;
    status: string;
    inputPreview: string | null;
    outputPreview: string | null;
}

export interface TurnUsage {
    inputTokens: number;
    outputTokens: number;
    totalTokens: number;
    contextUsed: number | null;
    contextLimit: number | null;
}

export type MessageRole = 'user' | 'assistant' | 'system';

export interface ChatMessage {
    id: string;
    conversationId: string;
    role: MessageRole;
    content: string;
    thinking: string | null;
    providerId: string | null;
    modelId: string | null;
    tools: ToolActivity[];
    attachments: AttachmentInput[];
    usage: TurnUsage | null;
    createdAt: string;
}

export interface ConversationSummary {
    id: string;
    title: string;
    providerId: string;
    modelId: string | null;
    projectDir: string | null;
    externalSessionId: string | null;
    updatedAt: string;
    messageCount: number;
}

export interface PermissionOption {
    optionId: string;
    name: string;
    kind: string;
}

export interface PermissionPrompt {
    requestId: string;
    taskId: string;
    title: string;
    toolName: string;
    commandPreview: string | null;
    options: PermissionOption[];
}

export type OrbBehavior = 'follow_cursor' | 'roaming_to_target' | 'orbiting';

export interface OrbSnapshot {
    state: AppStateKind;
    behavior: OrbBehavior;
    statusLabel: string | null;
    visible: boolean;
    cursorX: number;
    cursorY: number;
    orbX: number;
    orbY: number;
    targetX: number | null;
    targetY: number | null;
    scale: number;
    docked: boolean;
}

export type AnnotationKind =
    | 'highlight_rect'
    | 'spotlight_ring'
    | 'arrow_pointer'
    | 'freehand_path'
    | 'callout_label'
    | 'card_panel';

export interface Point2D {
    x: number;
    y: number;
}

export interface CanvasAnnotation {
    id: string;
    kind: AnnotationKind;
    x: number;
    y: number;
    width: number | null;
    height: number | null;
    toX: number | null;
    toY: number | null;
    points: Point2D[];
    label: string | null;
    stepNumber: number | null;
    color: string;
    expiresAtMs: number | null;
}

export interface HitRect {
    x: number;
    y: number;
    width: number;
    height: number;
}

export interface GenerativeAction {
    do: 'ask' | 'open' | 'copy';
    value: string;
}

export interface BarDatum {
    label: string;
    value: number;
    tone?: string;
}

export interface PlotSeries {
    label?: string;
    tone?: string;
    points: Point2D[];
}

export interface PlotDot {
    x: number;
    y: number;
    label?: string;
}

export interface FlowNode {
    id: string;
    label: string;
    tone?: string;
}

export interface FlowLink {
    from: string;
    to: string;
    label?: string;
}

export interface TimelineEvent {
    when: string;
    text: string;
}

export interface QuizQuestion {
    text: string;
    options: string[];
    answer: string;
    explain?: string;
}

export interface MathStep {
    expr: string;
    note?: string;
}

export type GenerativeBlock =
    | { kind: 'note'; text: string; tone?: string }
    | { kind: 'list'; items: string[]; ordered?: boolean; checkable?: boolean }
    | { kind: 'bars'; bars: BarDatum[]; unit?: string }
    | {
          kind: 'graph';
          plots?: PlotSeries[];
          dots?: PlotDot[];
          xLabel?: string;
          yLabel?: string;
      }
    | { kind: 'flow'; nodes: FlowNode[]; links?: FlowLink[] }
    | { kind: 'table'; columns: string[]; rows: string[][] }
    | { kind: 'timeline'; events: TimelineEvent[] }
    | { kind: 'quiz'; questions: QuizQuestion[] }
    | { kind: 'math'; steps: MathStep[] }
    | { kind: 'button'; label: string; action: GenerativeAction }
    | { kind: 'html'; html: string; height?: number };

export interface GenerativeCard {
    id: string;
    title: string;
    subtitle?: string | null;
    displayId?: string | null;
    x: number;
    y: number;
    width: number;
    pinned: boolean;
    expanded: boolean;
    tone: string;
    blocks: GenerativeBlock[];
    expiresAtMs: number | null;
    createdAtMs: number;
}

export interface TaskTrailStep {
    id: string;
    label: string;
    status: 'pending' | 'now' | 'ok' | 'bad';
    detail?: string | null;
}

export interface TaskTrail {
    title: string;
    steps: TaskTrailStep[];
    done: boolean;
    expiresAtMs: number | null;
}

export interface CanvasSnapshot {
    interactive: boolean;
    displayId?: string | null;
    displayX: number;
    displayY: number;
    displayWidth: number;
    displayHeight: number;
    safeTop: number;
    safeRight: number;
    safeBottom: number;
    safeLeft: number;
    cornerRadius: number;
    annotations: CanvasAnnotation[];
    trailPoints: Point2D[];
    cards: GenerativeCard[];
    taskTrail: TaskTrail | null;
}

export interface DisplayInfo {
    id: string;
    name: string;
    x: number;
    y: number;
    width: number;
    height: number;
    visibleX: number;
    visibleY: number;
    visibleWidth: number;
    visibleHeight: number;
    safeTop: number;
    safeRight: number;
    safeBottom: number;
    safeLeft: number;
    cornerRadius: number;
    scaleFactor: number;
    isPrimary: boolean;
}

export interface DesktopWindowInfo {
    windowId: number;
    ownerName: string;
    title: string;
    x: number;
    y: number;
    width: number;
    height: number;
    layer: number;
}

export interface PermissionAuditStatus {
    screenRecording: boolean;
    accessibility: boolean;
    microphone: boolean;
    keychainAvailable: boolean;
    platform: string;
}

export interface AuditLogEntry {
    id: string;
    category: string;
    summary: string;
    detail: string | null;
    createdAt: string;
}

export interface ActiveTaskInfo {
    taskId: string;
    conversationId: string;
    providerId: string;
    modelId: string | null;
    startedAt: string;
    state: AppStateKind;
}

export type StreamEvent =
    | {
          type: 'started';
          task_id: string;
          conversation_id: string;
          message_id: string;
      }
    | {
          type: 'state_changed';
          task_id: string;
          state: AppStateKind;
          label: string | null;
      }
    | {
          type: 'text_delta';
          task_id: string;
          delta: string;
      }
    | {
          type: 'thought_delta';
          task_id: string;
          delta: string;
      }
    | {
          type: 'tool_call';
          task_id: string;
          tool: ToolActivity;
      }
    | {
          type: 'permission_request';
          task_id: string;
          prompt: PermissionPrompt;
      }
    | {
          type: 'usage';
          task_id: string;
          usage: TurnUsage;
      }
    | {
          type: 'session_bound';
          conversation_id: string;
          external_session_id: string;
      }
    | {
          type: 'title_updated';
          conversation_id: string;
          title: string;
      }
    | {
          type: 'completed';
          task_id: string;
          conversation_id: string;
          message: ChatMessage;
      }
    | {
          type: 'cancelled';
          task_id: string;
          conversation_id: string;
      }
    | {
          type: 'steer_applied';
          task_id: string;
          conversation_id: string;
          mode: SteerMode;
          text: string;
      }
    | {
          type: 'error';
          task_id: string;
          conversation_id: string;
          error: string;
      };

export type SteerMode = 'inject' | 'redirect' | 'cancel';

export interface SteerDirective {
    taskId: string;
    mode: SteerMode;
    text: string;
}

export interface SteerAck {
    taskId: string;
    mode: SteerMode;
    accepted: boolean;
    queuedCount: number;
    message: string | null;
}

export interface RunPromptRequest {
    conversationId: string | null;
    prompt: string;
    providerId: string | null;
    modelId: string | null;
    projectDir: string | null;
    executionMode: ExecutionMode | null;
    attachments: AttachmentInput[];
}
