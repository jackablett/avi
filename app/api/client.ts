import { invoke } from '@tauri-apps/api/core';
import type {
    ActiveTaskInfo,
    AppSettings,
    AppStateKind,
    AppUpdateInfo,
    AttachmentInput,
    AuditLogEntry,
    CanvasAnnotation,
    CanvasSnapshot,
    ChatMessage,
    ConversationSummary,
    DesktopWindowInfo,
    DisplayInfo,
    GenerativeAction,
    GenerativeCard,
    HitRect,
    McpServerConfig,
    McpToolInfo,
    ModelInfo,
    OrbSnapshot,
    PermissionAuditStatus,
    ProviderConfig,
    ProviderHealth,
    ProviderView,
    RunPromptRequest,
    SteerAck,
    SteerDirective,
} from './types';

export const aviApi = {
    getSettings: () => invoke<AppSettings>('get_settings'),
    saveSettings: (settings: AppSettings) => invoke<AppSettings>('save_settings', { settings }),

    listProviders: () => invoke<ProviderView[]>('list_providers'),
    saveProvider: (config: ProviderConfig, apiKey: string | null) =>
        invoke<ProviderView>('save_provider', { config, apiKey }),
    deleteProvider: (providerId: string) => invoke<void>('delete_provider', { providerId }),
    clearProviderSecret: (providerId: string) =>
        invoke<void>('clear_provider_secret', { providerId }),
    probeProvider: (providerId: string) => invoke<ProviderHealth>('probe_provider', { providerId }),
    discoverProviderModels: (providerId: string) =>
        invoke<ModelInfo[]>('discover_provider_models', { providerId }),

    listConversations: () => invoke<ConversationSummary[]>('list_conversations'),
    searchConversations: (query: string) =>
        invoke<ConversationSummary[]>('search_conversations', { query }),
    renameConversation: (conversationId: string, title: string) =>
        invoke<void>('rename_conversation', { conversationId, title }),
    getConversationMessages: (conversationId: string) =>
        invoke<ChatMessage[]>('get_conversation_messages', { conversationId }),
    deleteConversation: (conversationId: string) =>
        invoke<void>('delete_conversation', { conversationId }),
    clearAllConversations: () => invoke<void>('clear_all_conversations'),

    listMcpServers: () => invoke<McpServerConfig[]>('list_mcp_servers'),
    saveMcpServer: (server: McpServerConfig) =>
        invoke<McpServerConfig>('save_mcp_server', { server }),
    testMcpServer: (serverId: string) => invoke<McpToolInfo[]>('test_mcp_server', { serverId }),
    deleteMcpServer: (serverId: string) => invoke<void>('delete_mcp_server', { serverId }),

    runPrompt: (request: RunPromptRequest) => invoke<ActiveTaskInfo>('run_prompt', { request }),
    cancelTask: (taskId: string) => invoke<boolean>('cancel_task', { taskId }),
    steerActiveRun: (directive: SteerDirective) =>
        invoke<SteerAck>('steer_active_run', { directive }),
    resolvePermission: (requestId: string, optionId: string) =>
        invoke<boolean>('resolve_permission', { requestId, optionId }),
    listActiveTasks: () => invoke<ActiveTaskInfo[]>('list_active_tasks'),

    getOrbSnapshot: () => invoke<OrbSnapshot>('get_orb_snapshot'),
    getCanvasSnapshot: () => invoke<CanvasSnapshot>('get_canvas_snapshot'),
    toggleOrb: () => invoke<boolean>('toggle_orb'),
    roamOrb: (x: number, y: number, durationMs: number | null, label: string | null) =>
        invoke<void>('roam_orb', { x, y, durationMs, label }),
    returnOrb: () => invoke<void>('return_orb'),
    dockOrb: (x: number, y: number) => invoke<void>('dock_orb', { x, y }),
    undockOrb: () => invoke<void>('undock_orb'),
    setOrbState: (kind: AppStateKind, label: string | null) =>
        invoke<void>('set_orb_state', { kind, label }),

    setCanvasInteractive: (interactive: boolean) =>
        invoke<void>('set_canvas_interactive', { interactive }),
    pushCanvasAnnotation: (annotation: CanvasAnnotation) =>
        invoke<void>('push_canvas_annotation', { annotation }),
    clearCanvasAnnotations: () => invoke<void>('clear_canvas_annotations'),
    updateCanvasHitRects: (rects: HitRect[]) => invoke<void>('update_canvas_hit_rects', { rects }),
    pushGenerativeCard: (card: GenerativeCard) => invoke<void>('push_generative_card', { card }),
    updateGenerativeCard: (
        id: string,
        patch: { x?: number; y?: number; pinned?: boolean; expanded?: boolean }
    ) =>
        invoke<void>('update_generative_card', {
            id,
            x: patch.x ?? null,
            y: patch.y ?? null,
            pinned: patch.pinned ?? null,
            expanded: patch.expanded ?? null,
        }),
    dismissGenerativeCard: (id: string) => invoke<void>('dismiss_generative_card', { id }),
    executeUiAction: (action: GenerativeAction) => invoke<void>('execute_ui_action', { action }),
    annotateDesktopWindow: (ownerQuery: string, label: string | null) =>
        invoke<DesktopWindowInfo | null>('annotate_desktop_window', {
            ownerQuery,
            label,
        }),
    listDesktopWindows: () => invoke<DesktopWindowInfo[]>('list_desktop_windows'),
    listDisplays: () => invoke<DisplayInfo[]>('list_displays'),
    getActiveDisplay: () => invoke<DisplayInfo | null>('get_active_display'),

    checkOsPermissions: () => invoke<PermissionAuditStatus>('check_os_permissions'),
    requestOsPermission: (kind: string) => invoke<boolean>('request_os_permission', { kind }),
    openPrivacySettings: (kind: string) => invoke<void>('open_privacy_settings', { kind }),
    captureClipboardContext: () => invoke<AttachmentInput>('capture_clipboard_context'),
    copyToClipboard: (text: string) => invoke<void>('copy_to_clipboard', { text }),
    captureScreenContext: (annotated: boolean) =>
        invoke<AttachmentInput>('capture_screen_context', { annotated }),

    speakResponse: (text: string) => invoke<void>('speak_response', { text }),
    stopSpeaking: () => invoke<void>('stop_speaking'),
    startVoiceCapture: (continuous: boolean) => invoke<void>('start_voice_capture', { continuous }),
    stopVoiceCapture: () => invoke<void>('stop_voice_capture'),
    listSystemVoices: (locale?: string | null) =>
        invoke<string[]>('list_system_voices', { locale: locale ?? null }),
    getSpeechMode: () => invoke<boolean>('get_speech_mode'),
    setSpeechMode: (enabled: boolean) => invoke<boolean>('set_speech_mode', { enabled }),
    transcribeAudioWav: (wavBase64: string) =>
        invoke<string>('transcribe_audio_wav', { wavBase64 }),
    listAuditLog: () => invoke<AuditLogEntry[]>('list_audit_log'),

    showCommandWindow: () => invoke<void>('show_command_window'),
    completeScreenAnnotation: () => invoke<void>('complete_screen_annotation'),
    hideCommandWindow: () => invoke<void>('hide_command_window'),
    toggleQuickChat: () => invoke<boolean>('toggle_quick_chat'),
    showQuickChat: () => invoke<boolean>('show_quick_chat'),
    hideQuickChat: () => invoke<boolean>('hide_quick_chat'),
    openSettingsWindow: () => invoke<void>('open_settings_window'),
    openOnboardingWindow: () => invoke<void>('open_onboarding_window'),
    completeOnboarding: (origin?: { originX: number; originY: number }) =>
        invoke<AppSettings>('complete_onboarding', {
            originX: origin?.originX ?? null,
            originY: origin?.originY ?? null,
        }),
    resetApp: () => invoke<void>('reset_app'),
    getAppUpdateState: () => invoke<AppUpdateInfo>('get_app_update_state'),
    checkAppUpdates: (respectSkipped = false) =>
        invoke<AppUpdateInfo>('check_app_updates', { respectSkipped }),
    installAppUpdate: () => invoke<string>('install_app_update'),
};
