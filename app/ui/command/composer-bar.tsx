import { useEffect, useState, type RefObject } from 'react';
import {
    ArrowUp,
    Camera,
    Clipboard,
    Eye,
    FolderOpen,
    LayoutGrid,
    Mic,
    MicOff,
    PenTool,
    RefreshCw,
    RotateCcw,
    Square,
    Trash2,
    X,
} from 'lucide-react';
import { cn } from '@/shared/cn';
import type { VoiceStatus } from '@/hooks/use-voice-mode';
import type { AppSettings, AttachmentInput, ProviderView, SteerMode } from '@/api/types';
import { Badge, StatusDot } from '@/ui/controls/badge';
import { Button, IconButton } from '@/ui/controls/button';
import { SelectMenu } from '@/ui/controls/select-menu';

const SLASH_HINTS = [
    { cmd: '/ui ', label: '/ui', desc: 'Render an interactive desktop card' },
    { cmd: '/draw', label: '/draw', desc: 'Open screen annotation overlay' },
    { cmd: '/spotlight ', label: '/spotlight', desc: 'Highlight any open window' },
    { cmd: '/clear', label: '/clear', desc: 'Clear cards and screen annotations' },
    { cmd: '/return', label: '/return', desc: 'Return companion orb to cursor' },
];

interface ComposerBarProps {
    prompt: string;
    onPromptChange: (value: string) => void;
    attachments: AttachmentInput[];
    onRemoveAttachment: (index: number) => void;
    inputRef: RefObject<HTMLTextAreaElement | null>;
    activeProvider: ProviderView | null;
    providerOptions: { value: string; label: string }[];
    activeModelId: string | null;
    modelOptions: { value: string; label: string }[];
    discoveringModels: boolean;
    onChangeProvider: (providerId: string) => void;
    onChangeModel: (modelId: string | null) => void;
    onDiscoverModels: () => void;
    settings: AppSettings | null;
    activeTaskId: string | null;
    activeSteerNotice: { mode: SteerMode; text: string } | null;
    listening: boolean;
    voiceStatus: VoiceStatus;
    partialTranscript: string;
    audioLevel: number;
    onStopListening: () => void;
    onStartDictation: () => void;
    onSubmit: () => void;
    onSteer: (mode: SteerMode) => void;
    onCancel: () => void;
    onSelectProject: () => void;
    onClearProject: () => void;
    onAttachClipboard: () => void;
    onAttachScreen: () => void;
}

export const ComposerBar = ({
    prompt,
    onPromptChange,
    attachments,
    onRemoveAttachment,
    inputRef,
    activeProvider,
    providerOptions,
    activeModelId,
    modelOptions,
    discoveringModels,
    onChangeProvider,
    onChangeModel,
    onDiscoverModels,
    settings,
    activeTaskId,
    activeSteerNotice,
    listening,
    voiceStatus,
    partialTranscript,
    audioLevel,
    onStopListening,
    onStartDictation,
    onSubmit,
    onSteer,
    onCancel,
    onSelectProject,
    onClearProject,
    onAttachClipboard,
    onAttachScreen,
}: ComposerBarProps) => {
    const [slashIndex, setSlashIndex] = useState(0);

    useEffect(() => {
        const el = inputRef.current;
        if (!el) return;
        el.style.height = 'auto';
        el.style.height = `${Math.min(160, Math.max(24, el.scrollHeight))}px`;
    }, [prompt, inputRef]);

    const slashQuery = prompt.startsWith('/') && !prompt.includes(' ') && !activeTaskId;
    const filteredSlash = slashQuery
        ? SLASH_HINTS.filter((h) => h.cmd.toLowerCase().startsWith(prompt.toLowerCase()))
        : [];
    const showSlashMenu = filteredSlash.length > 0;

    useEffect(() => {
        setSlashIndex(0);
    }, [prompt]);

    const renderSlashIcon = (label: string) => {
        switch (label) {
            case '/ui':
                return <LayoutGrid className="w-3.5 h-3.5 shrink-0" />;
            case '/draw':
                return <PenTool className="w-3.5 h-3.5 shrink-0" />;
            case '/spotlight':
                return <Eye className="w-3.5 h-3.5 shrink-0" />;
            case '/clear':
                return <Trash2 className="w-3.5 h-3.5 shrink-0" />;
            default:
                return <RotateCcw className="w-3.5 h-3.5 shrink-0" />;
        }
    };

    return (
        <footer className="px-5 pb-4 pt-2 shrink-0 relative">
            <div className="max-w-[700px] mx-auto w-full relative">
                {showSlashMenu && (
                    <div className="avi-popover rounded-[11px] absolute left-0 bottom-full mb-2 z-30 w-full max-w-[380px] p-1.5 flex flex-col gap-0.5">
                        <div className="px-2.5 py-1 flex items-center justify-between text-[10px] text-[var(--avi-text-muted)]">
                            <span className="font-medium">Commands</span>
                            <span className="font-pixel">Tab · Enter</span>
                        </div>
                        {filteredSlash.map((item, idx) => {
                            const selected = idx === Math.min(slashIndex, filteredSlash.length - 1);
                            return (
                                <button
                                    key={item.cmd}
                                    type="button"
                                    onMouseEnter={() => setSlashIndex(idx)}
                                    onClick={() => {
                                        onPromptChange(item.cmd);
                                        inputRef.current?.focus();
                                    }}
                                    className={`w-full flex items-center justify-between gap-3 px-2.5 py-1.5 rounded-[7px] text-xs cursor-pointer text-left transition-colors ${
                                        selected
                                            ? 'bg-[var(--avi-surface-hover)] text-[var(--avi-text)]'
                                            : 'text-[var(--avi-text-secondary)] hover:bg-[var(--avi-surface-hover)] hover:text-[var(--avi-text)]'
                                    }`}
                                >
                                    <span className="inline-flex items-center gap-2 min-w-0">
                                        <span
                                            className={
                                                selected
                                                    ? 'text-[var(--avi-accent)]'
                                                    : 'text-[var(--avi-text-muted)]'
                                            }
                                        >
                                            {renderSlashIcon(item.label)}
                                        </span>
                                        <span className="font-pixel text-[11px] font-medium text-[var(--avi-text)]">
                                            {item.label}
                                        </span>
                                    </span>
                                    <span className="text-[11px] text-[var(--avi-text-muted)] truncate">
                                        {item.desc}
                                    </span>
                                </button>
                            );
                        })}
                    </div>
                )}

                {activeTaskId && activeSteerNotice && (
                    <div className="mb-2 rounded-[9px] border border-[var(--avi-border-strong)] bg-[var(--avi-surface)] flex items-center justify-between gap-2 px-3 py-1.5 text-xs">
                        <div className="flex items-center gap-2 min-w-0">
                            <StatusDot tone="accent" pulse />
                            <span className="font-medium text-[11px] uppercase tracking-wide text-[var(--avi-accent)] shrink-0">
                                {activeSteerNotice.mode === 'redirect' ? 'Redirecting' : 'Queued'}
                            </span>
                            <span className="text-[11.5px] truncate text-[var(--avi-text-secondary)]">
                                {activeSteerNotice.text}
                            </span>
                        </div>
                    </div>
                )}

                {(listening || voiceStatus === 'transcribing') && (
                    <div className="mb-2 rounded-[9px] border border-[var(--avi-border-strong)] bg-[var(--avi-surface)] flex items-center justify-between px-3 py-1.5 text-xs">
                        <div className="flex items-center gap-2.5 min-w-0">
                            <StatusDot tone="accent" pulse />
                            {listening && (
                                <div className="flex items-center gap-0.5 h-3.5 shrink-0">
                                    {[0.35, 0.7, 1, 0.65, 0.4].map((weight, idx) => (
                                        <span
                                            key={idx}
                                            className="w-0.5 rounded-full bg-[var(--avi-accent)] transition-[height] duration-75"
                                            style={{
                                                height: `${Math.max(3, Math.round(3 + audioLevel * 11 * weight))}px`,
                                            }}
                                        />
                                    ))}
                                </div>
                            )}
                            <span className="text-[11.5px] truncate text-[var(--avi-text)]">
                                {voiceStatus === 'transcribing'
                                    ? partialTranscript
                                        ? `Transcribing: ${partialTranscript}`
                                        : 'Transcribing speech...'
                                    : 'Listening... pause to send'}
                            </span>
                        </div>
                        {listening && (
                            <button
                                type="button"
                                onClick={onStopListening}
                                className="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--avi-text-secondary)] hover:text-[var(--avi-text)] cursor-pointer shrink-0"
                            >
                                <MicOff className="w-3 h-3" />
                                <span>Stop</span>
                            </button>
                        )}
                    </div>
                )}

                <div className="rounded-[12px] border border-[var(--avi-border-strong)] bg-[var(--avi-surface)] shadow-[var(--avi-elevation)] focus-within:border-[var(--avi-accent)] focus-within:shadow-[0_0_0_2px_var(--avi-accent-soft)] transition-all px-3.5 pt-2.5 pb-2 flex flex-col gap-2">
                    {((activeProvider?.capabilities.workingDirectory &&
                        settings?.activeProjectDir) ||
                        attachments.length > 0) && (
                        <div className="flex flex-wrap items-center gap-1.5 pb-0.5">
                            {activeProvider?.capabilities.workingDirectory &&
                                settings?.activeProjectDir && (
                                    <Badge
                                        variant="accent"
                                        className="h-6 pl-2 pr-1.5 max-w-[200px] text-[var(--avi-text)]"
                                    >
                                        <FolderOpen className="w-3 h-3 text-[var(--avi-accent)] shrink-0" />
                                        <button
                                            type="button"
                                            onClick={onSelectProject}
                                            title={settings.activeProjectDir}
                                            className="truncate cursor-pointer hover:underline"
                                        >
                                            {settings.activeProjectDir.split('/').pop() ||
                                                settings.activeProjectDir}
                                        </button>
                                        <button
                                            type="button"
                                            aria-label="Clear workspace"
                                            onClick={onClearProject}
                                            className="text-[var(--avi-text-muted)] hover:text-[var(--avi-text)] cursor-pointer shrink-0"
                                        >
                                            <X className="w-3 h-3" />
                                        </button>
                                    </Badge>
                                )}
                            {attachments.map((att, idx) => (
                                <Badge
                                    key={`${att.label}-${idx}`}
                                    variant="surface"
                                    className="h-6 pl-2 pr-1.5 text-[var(--avi-text)]"
                                >
                                    <span className="truncate max-w-[160px]">{att.label}</span>
                                    <button
                                        type="button"
                                        aria-label={`Remove ${att.label}`}
                                        onClick={() => onRemoveAttachment(idx)}
                                        className="text-[var(--avi-text-muted)] hover:text-[var(--avi-danger)] cursor-pointer shrink-0"
                                    >
                                        <X className="w-3 h-3" />
                                    </button>
                                </Badge>
                            ))}
                        </div>
                    )}

                    <textarea
                        ref={inputRef}
                        value={prompt}
                        onChange={(e) => onPromptChange(e.target.value)}
                        onKeyDown={(e) => {
                            if (showSlashMenu) {
                                if (e.key === 'ArrowDown') {
                                    e.preventDefault();
                                    setSlashIndex((i) => (i + 1) % filteredSlash.length);
                                    return;
                                }
                                if (e.key === 'ArrowUp') {
                                    e.preventDefault();
                                    setSlashIndex(
                                        (i) => (i - 1 + filteredSlash.length) % filteredSlash.length
                                    );
                                    return;
                                }
                                if (e.key === 'Tab' || (e.key === 'Enter' && !e.shiftKey)) {
                                    const chosen =
                                        filteredSlash[
                                            Math.min(slashIndex, filteredSlash.length - 1)
                                        ];
                                    if (chosen) {
                                        e.preventDefault();
                                        onPromptChange(chosen.cmd);
                                        return;
                                    }
                                }
                            }
                            if (e.key === 'Enter' && !e.shiftKey) {
                                e.preventDefault();
                                if (activeTaskId) {
                                    if (prompt.trim()) {
                                        onSteer('inject');
                                    }
                                } else {
                                    onSubmit();
                                }
                            }
                        }}
                        rows={1}
                        placeholder={
                            activeTaskId
                                ? 'Steer live run (Enter to inject, or click Redirect)...'
                                : 'Ask avi. anything (/ui, /draw, /spotlight)'
                        }
                        className="w-full min-h-[26px] resize-none bg-transparent text-[13.5px] leading-relaxed text-[var(--avi-text)] placeholder:text-[var(--avi-text-muted)] outline-none selectable"
                    />

                    <div className="flex items-center justify-between gap-2 pt-2 border-t border-[var(--avi-border)]">
                        <div className="flex items-center gap-1 text-[11px] text-[var(--avi-text-secondary)] min-w-0 flex-1 overflow-hidden">
                            {providerOptions.length > 1 && (
                                <SelectMenu
                                    variant="toolbar"
                                    className="max-w-[140px] shrink"
                                    value={activeProvider?.config.id ?? ''}
                                    options={providerOptions}
                                    onChange={onChangeProvider}
                                />
                            )}

                            {activeProvider && (
                                <div className="flex items-center gap-0.5 min-w-0 shrink">
                                    <SelectMenu
                                        variant="toolbar"
                                        className="max-w-[180px]"
                                        value={activeModelId ?? ''}
                                        options={modelOptions}
                                        onChange={(val) => onChangeModel(val || null)}
                                    />
                                    <IconButton
                                        aria-label="Refresh live models"
                                        title="Refresh live models"
                                        onClick={onDiscoverModels}
                                    >
                                        <RefreshCw
                                            className={cn(
                                                'w-3.5 h-3.5',
                                                discoveringModels &&
                                                    'animate-spin text-[var(--avi-accent)]'
                                            )}
                                        />
                                    </IconButton>
                                </div>
                            )}
                        </div>

                        <div className="flex items-center gap-1 shrink-0">
                            {activeProvider?.capabilities.workingDirectory && settings && (
                                <IconButton
                                    active={Boolean(settings.activeProjectDir)}
                                    aria-label="Select workspace folder"
                                    onClick={onSelectProject}
                                    title={
                                        settings.activeProjectDir
                                            ? `Workspace: ${settings.activeProjectDir}`
                                            : 'Select workspace folder'
                                    }
                                    className={
                                        settings.activeProjectDir
                                            ? 'bg-[var(--avi-accent-soft)] text-[var(--avi-accent)]'
                                            : undefined
                                    }
                                >
                                    <FolderOpen className="w-3.5 h-3.5" />
                                </IconButton>
                            )}

                            {(settings?.privacy.allowClipboardContext ?? true) && (
                                <IconButton
                                    aria-label="Attach clipboard"
                                    title="Attach clipboard content"
                                    onClick={onAttachClipboard}
                                >
                                    <Clipboard className="w-3.5 h-3.5" />
                                </IconButton>
                            )}

                            {(settings?.privacy.allowScreenContext ?? true) &&
                                (activeProvider?.capabilities.vision ?? true) && (
                                    <IconButton
                                        aria-label="Attach screen capture"
                                        title="Attach screen capture"
                                        onClick={onAttachScreen}
                                    >
                                        <Camera className="w-3.5 h-3.5" />
                                    </IconButton>
                                )}

                            {(settings?.voice.inputEnabled ?? true) && (
                                <IconButton
                                    active={listening}
                                    aria-label="Dictate"
                                    title={listening ? 'Stop dictation' : 'Dictate prompt'}
                                    onClick={onStartDictation}
                                    className={
                                        listening
                                            ? 'bg-[var(--avi-accent-soft)] text-[var(--avi-accent)]'
                                            : undefined
                                    }
                                >
                                    <Mic className="w-3.5 h-3.5" />
                                </IconButton>
                            )}

                            <span className="w-px h-4 bg-[var(--avi-border)] mx-0.5 shrink-0" />

                            {activeTaskId ? (
                                <div className="flex items-center gap-1">
                                    {prompt.trim() && (
                                        <>
                                            <Button
                                                variant="primary"
                                                size="sm"
                                                onClick={() => onSteer('inject')}
                                            >
                                                Inject
                                            </Button>
                                            <Button
                                                variant="secondary"
                                                size="sm"
                                                onClick={() => onSteer('redirect')}
                                            >
                                                Redirect
                                            </Button>
                                        </>
                                    )}
                                    <Button
                                        variant="secondary"
                                        size="sm"
                                        onClick={onCancel}
                                        icon={
                                            <Square className="w-2.5 h-2.5 fill-[var(--avi-danger)] text-[var(--avi-danger)]" />
                                        }
                                    >
                                        Stop
                                    </Button>
                                </div>
                            ) : (
                                <Button
                                    variant={
                                        prompt.trim() || attachments.length > 0
                                            ? 'primary'
                                            : 'secondary'
                                    }
                                    size="sm"
                                    aria-label="Send prompt"
                                    onClick={onSubmit}
                                    disabled={!prompt.trim() && attachments.length === 0}
                                    className="w-7 px-0"
                                    icon={<ArrowUp className="w-3.5 h-3.5 stroke-[2.25]" />}
                                />
                            )}
                        </div>
                    </div>
                </div>
            </div>
        </footer>
    );
};
