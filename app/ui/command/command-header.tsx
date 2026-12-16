import { AnimatePresence, motion } from 'motion/react';
import { Download, Mic, PanelLeft, PenTool, Plus, Settings, Volume2, VolumeX } from 'lucide-react';
import { aviApi } from '@/api/client';
import type {
    AppSettings,
    AppStateKind,
    AppUpdateInfo,
    HealthLevel,
    ProviderView,
} from '@/api/types';
import { formatShortcutLabel } from '@/shared/shortcuts';
import { AviOrb } from '@/ui/components/avi-orb';
import { IconButton } from '@/ui/controls/button';
import { Switch } from '@/ui/controls/switch';

const statusLedColor = (level?: HealthLevel): string => {
    switch (level) {
        case 'ready':
            return 'var(--avi-success)';
        case 'missing_api_key':
        case 'auth_required':
            return 'var(--avi-warning)';
        case 'missing_binary':
        case 'unavailable':
            return 'var(--avi-danger)';
        default:
            return 'var(--avi-text-muted)';
    }
};

interface CommandHeaderProps {
    isMac: boolean;
    showHistory: boolean;
    discoveringModels: boolean;
    orbState: AppStateKind;
    settings: AppSettings | null;
    activeProvider: ProviderView | null | undefined;
    showVoiceMenu: boolean;
    speechMode: boolean;
    voiceListening: boolean;
    availableUpdate: AppUpdateInfo | null;
    onOpenUpdate: () => void;
    onToggleHistory: () => void;
    onToggleVoiceMenu: () => void;
    onCloseVoiceMenu: () => void;
    onToggleSpokenReplies: (next: boolean) => void;
    onNewChat: () => void;
}

export const CommandHeader = ({
    isMac,
    showHistory,
    discoveringModels,
    orbState,
    settings,
    activeProvider,
    showVoiceMenu,
    speechMode,
    voiceListening,
    availableUpdate,
    onOpenUpdate,
    onToggleHistory,
    onToggleVoiceMenu,
    onCloseVoiceMenu,
    onToggleSpokenReplies,
    onNewChat,
}: CommandHeaderProps) => (
    <>
        <header
            data-tauri-drag-region
            className={`h-8 pr-2.5 border-b border-[var(--avi-border)] bg-[var(--avi-toolbar-bg)] flex items-center justify-between gap-3 shrink-0 ${
                isMac ? 'pl-[82px]' : 'pl-2.5'
            }`}
        >
            <div data-tauri-drag-region className="flex items-center gap-1.5 min-w-0">
                <IconButton
                    size="sm"
                    active={showHistory}
                    aria-label="Toggle chats sidebar"
                    onClick={onToggleHistory}
                    title="Chats"
                >
                    <PanelLeft className="w-3.5 h-3.5" />
                </IconButton>

                <span className="w-px h-3 bg-[var(--avi-border)] mx-0.5 shrink-0" />

                <div
                    data-tauri-drag-region
                    className="flex items-center gap-1.5 select-none pointer-events-none min-w-0"
                >
                    <AviOrb
                        state={discoveringModels ? 'executing' : orbState}
                        size={15}
                        accentColor={settings?.accentColor}
                    />
                    <span className="text-[13.5px] leading-none font-display font-bold tracking-tight text-[var(--avi-text)] shrink-0">
                        avi.
                    </span>
                    {activeProvider && (
                        <span
                            className="w-1.5 h-1.5 rounded-[1px] ml-0.5 shrink-0"
                            style={{
                                backgroundColor: statusLedColor(activeProvider.status.level),
                            }}
                            title={`${activeProvider.config.name}: ${activeProvider.status.message}`}
                        />
                    )}
                </div>
            </div>

            <div data-tauri-drag-region className="flex items-center gap-0.5 shrink-0">
                {availableUpdate?.updateAvailable && availableUpdate.latestVersion && (
                    <button
                        type="button"
                        onClick={onOpenUpdate}
                        title={`Update available: v${availableUpdate.latestVersion}`}
                        className="inline-flex items-center gap-1.5 h-6 px-2 mr-0.5 rounded-[6px] text-[11px] font-medium bg-[var(--avi-accent-soft)] text-[var(--avi-accent)] hover:brightness-110 transition-all cursor-pointer"
                    >
                        <Download className="w-3 h-3" />
                        <span>v{availableUpdate.latestVersion}</span>
                        <span
                            className="w-1.5 h-1.5 rounded-[1px] animate-pulse"
                            style={{ backgroundColor: 'var(--avi-accent)' }}
                        />
                    </button>
                )}

                <button
                    type="button"
                    onClick={onToggleVoiceMenu}
                    title={`Speech Mode (${formatShortcutLabel(
                        settings?.shortcuts.toggleSpeech ?? 'Alt+Shift+V'
                    )})`}
                    className={`inline-flex items-center gap-1.5 h-6 px-2 rounded-[6px] text-[11.5px] font-medium transition-colors cursor-pointer ${
                        speechMode || voiceListening
                            ? 'bg-[var(--avi-surface-hover)] text-[var(--avi-text)]'
                            : 'text-[var(--avi-text-secondary)] hover:bg-[var(--avi-surface-hover)] hover:text-[var(--avi-text)]'
                    }`}
                >
                    <Mic
                        className={`w-3 h-3 ${voiceListening ? 'animate-pulse text-[var(--avi-accent)]' : ''}`}
                    />
                    <span>Speech</span>
                    {(speechMode || voiceListening) && (
                        <span
                            className="w-1.5 h-1.5 rounded-[1px] animate-pulse"
                            style={{ backgroundColor: 'var(--avi-accent)' }}
                        />
                    )}
                </button>

                <span className="w-px h-3 bg-[var(--avi-border)] mx-1 shrink-0" />

                <IconButton
                    size="sm"
                    aria-label="Draw on screen"
                    onClick={() => void aviApi.setCanvasInteractive(true)}
                    title={`Draw on screen (${formatShortcutLabel(
                        settings?.shortcuts.toggleAnnotate ?? 'Alt+Shift+A'
                    )})`}
                >
                    <PenTool className="w-3.5 h-3.5" />
                </IconButton>

                <IconButton
                    size="sm"
                    aria-label="New chat"
                    onClick={onNewChat}
                    title={`New chat (${formatShortcutLabel('CommandOrControl+N')})`}
                >
                    <Plus className="w-3.5 h-3.5" />
                </IconButton>

                <IconButton
                    size="sm"
                    aria-label="Open settings"
                    onClick={() => void aviApi.openSettingsWindow()}
                    title={`Settings (${formatShortcutLabel('CommandOrControl+,')})`}
                >
                    <Settings className="w-3.5 h-3.5" />
                </IconButton>
            </div>
        </header>

        <AnimatePresence>
            {showVoiceMenu && settings && (
                <>
                    <div className="fixed inset-0 z-20" onClick={onCloseVoiceMenu} />
                    <motion.div
                        initial={{ opacity: 0, y: -6 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -6 }}
                        className="avi-popover rounded-[12px] absolute right-2.5 top-9 z-30 w-56 p-3 flex flex-col gap-2.5"
                    >
                        <div className="flex items-center justify-between">
                            <span className="text-xs font-medium text-[var(--avi-text)]">
                                Speech Mode
                            </span>
                            <Switch
                                checked={speechMode}
                                ariaLabel="Toggle Speech Mode"
                                onChange={(next) => void aviApi.setSpeechMode(next)}
                            />
                        </div>
                        <div className="flex items-center justify-between text-xs text-[var(--avi-text-secondary)]">
                            <span className="inline-flex items-center gap-1.5">
                                {settings.voice.spokenResponses ? (
                                    <Volume2 className="w-3.5 h-3.5 text-[var(--avi-accent)]" />
                                ) : (
                                    <VolumeX className="w-3.5 h-3.5" />
                                )}
                                Spoken replies
                            </span>
                            <Switch
                                checked={settings.voice.spokenResponses}
                                ariaLabel="Toggle spoken replies"
                                onChange={onToggleSpokenReplies}
                            />
                        </div>
                        <button
                            type="button"
                            onClick={() => {
                                onCloseVoiceMenu();
                                void aviApi.openSettingsWindow();
                            }}
                            className="text-left text-[11px] font-medium text-[var(--avi-accent)] hover:underline cursor-pointer"
                        >
                            Configure voice & rate
                        </button>
                    </motion.div>
                </>
            )}
        </AnimatePresence>
    </>
);
