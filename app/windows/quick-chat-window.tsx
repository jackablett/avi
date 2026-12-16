import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { ArrowUp, CornerDownLeft, Maximize2, X } from 'lucide-react';
import { aviApi } from '@/api/client';
import type {
    ChatMessage,
    OrbSnapshot,
    QuickChatAnchorSide,
    QuickChatPlacement,
} from '@/api/types';
import { useAviSettings } from '@/hooks/use-avi-settings';
import { useCommandStream } from '@/hooks/use-command-stream';
import { useTheme } from '@/hooks/use-theme';
import { cn } from '@/shared/cn';
import { subscribeTauriEvent } from '@/shared/tauri-events';
import { AviOrb } from '@/ui/components/avi-orb';
import { IconButton } from '@/ui/controls/button';

const initialOffsetForSide = (side: QuickChatAnchorSide): { x: number; y: number } => {
    switch (side) {
        case 'right':
            return { x: -10, y: 0 };
        case 'left':
            return { x: 10, y: 0 };
        case 'top':
            return { x: 0, y: 10 };
        case 'bottom':
            return { x: 0, y: -10 };
    }
};

const tailPositionClass = (side: QuickChatAnchorSide): string => {
    switch (side) {
        case 'right':
            return '-left-[5px] top-1/2 -translate-y-1/2 border-l border-b rotate-45';
        case 'left':
            return '-right-[5px] top-1/2 -translate-y-1/2 border-r border-t rotate-45';
        case 'top':
            return 'left-1/2 -bottom-[5px] -translate-x-1/2 border-r border-b rotate-45';
        case 'bottom':
            return 'left-1/2 -top-[5px] -translate-x-1/2 border-l border-t rotate-45';
    }
};

export const QuickChatWindow = () => {
    const { settings } = useAviSettings();
    const [visible, setVisible] = useState(true);
    const [anchorSide, setAnchorSide] = useState<QuickChatAnchorSide>('right');
    const [prompt, setPrompt] = useState('');
    const [submitting, setSubmitting] = useState(false);
    const [activeConvId, setActiveConvId] = useState<string | null>(null);
    const [, setMessages] = useState<ChatMessage[]>([]);
    const [errorBanner, setErrorBanner] = useState<string | null>(null);
    const [statusNote, setStatusNote] = useState<string | null>(null);
    const [orbVelocity, setOrbVelocity] = useState<{ vx: number; vy: number }>({ vx: 0, vy: 0 });
    const [orbHovered, setOrbHovered] = useState(false);
    const inputRef = useRef<HTMLInputElement | null>(null);
    const orbSlotRef = useRef<HTMLDivElement | null>(null);
    const focusTimerRef = useRef<number | null>(null);
    const openedAtRef = useRef<number>(Date.now());
    const lastPointerRef = useRef<{ x: number; y: number; at: number } | null>(null);
    const velocityDecayRef = useRef<number | null>(null);

    useTheme(settings?.theme, true, settings?.accentColor);

    const noopConversationUpdated = useCallback(async () => {}, []);

    const { orbState, activeTaskId, streamText, activeSteerNotice, steerRun } = useCommandStream({
        soundEffects: settings?.soundEffects ?? true,
        setActiveConvId,
        setMessages,
        setErrorBanner,
        onConversationUpdated: noopConversationUpdated,
    });

    const clearFocusTimer = useCallback(() => {
        if (focusTimerRef.current !== null) {
            window.clearTimeout(focusTimerRef.current);
            focusTimerRef.current = null;
        }
    }, []);

    const focusInput = useCallback(() => {
        clearFocusTimer();
        focusTimerRef.current = window.setTimeout(() => {
            focusTimerRef.current = null;
            inputRef.current?.focus();
            inputRef.current?.select();
        }, 25);
    }, [clearFocusTimer]);

    const dismiss = useCallback(() => {
        setVisible(false);
        void aviApi.hideQuickChat();
    }, []);

    useEffect(() => {
        openedAtRef.current = Date.now();
        focusInput();
        const unlistenOpened = subscribeTauriEvent<QuickChatPlacement>(
            'avi://quick-chat-opened',
            (ev) => {
                openedAtRef.current = Date.now();
                setAnchorSide(ev.payload.anchorSide);
                setErrorBanner(null);
                setStatusNote(null);
                setVisible(true);
                focusInput();
            }
        );
        const unlistenClosed = subscribeTauriEvent('avi://quick-chat-closed', () => {
            setVisible(false);
        });
        const scheduleVelocityDecay = () => {
            if (velocityDecayRef.current !== null) {
                window.clearTimeout(velocityDecayRef.current);
            }
            velocityDecayRef.current = window.setTimeout(() => {
                velocityDecayRef.current = null;
                setOrbVelocity({ vx: 0, vy: 0 });
            }, 160);
        };
        const unlistenOrb = subscribeTauriEvent<OrbSnapshot>('avi://orb', (ev) => {
            const now = performance.now();
            const prev = lastPointerRef.current;
            if (prev) {
                const dt = Math.max(0.016, (now - prev.at) / 1000);
                setOrbVelocity({
                    vx: (ev.payload.cursorX - prev.x) / dt,
                    vy: (ev.payload.cursorY - prev.y) / dt,
                });
                scheduleVelocityDecay();
            }
            lastPointerRef.current = { x: ev.payload.cursorX, y: ev.payload.cursorY, at: now };
        });
        const onPointerMove = (ev: PointerEvent) => {
            const rect = orbSlotRef.current?.getBoundingClientRect();
            if (rect) {
                const cx = rect.left + rect.width / 2;
                const cy = rect.top + rect.height / 2;
                const dx = ev.clientX - cx;
                const dy = ev.clientY - cy;
                setOrbHovered(Math.hypot(dx, dy) < 20);
                setOrbVelocity({
                    vx: Math.max(-600, Math.min(600, dx * 4.5)),
                    vy: Math.max(-600, Math.min(600, dy * 4.5)),
                });
                scheduleVelocityDecay();
            }
        };
        const onPointerLeave = () => {
            setOrbHovered(false);
        };
        const onBlur = () => {
            if (Date.now() - openedAtRef.current < 180) return;
            dismiss();
        };
        const onKeyDown = (ev: globalThis.KeyboardEvent) => {
            if (ev.key === 'Escape') {
                ev.preventDefault();
                dismiss();
            }
        };
        window.addEventListener('pointermove', onPointerMove);
        window.addEventListener('pointerleave', onPointerLeave);
        window.addEventListener('blur', onBlur);
        window.addEventListener('keydown', onKeyDown, true);
        return () => {
            clearFocusTimer();
            if (velocityDecayRef.current !== null) {
                window.clearTimeout(velocityDecayRef.current);
                velocityDecayRef.current = null;
            }
            unlistenOpened();
            unlistenClosed();
            unlistenOrb();
            window.removeEventListener('pointermove', onPointerMove);
            window.removeEventListener('pointerleave', onPointerLeave);
            window.removeEventListener('blur', onBlur);
            window.removeEventListener('keydown', onKeyDown, true);
        };
    }, [clearFocusTimer, dismiss, focusInput]);

    const handleSubmit = useCallback(async () => {
        const trimmed = prompt.trim();
        if (!trimmed || submitting) return;

        setSubmitting(true);
        setErrorBanner(null);
        try {
            if (activeTaskId) {
                const ack = await steerRun('inject', trimmed);
                if (ack?.accepted) {
                    setPrompt('');
                    setStatusNote('Steered active task');
                }
            } else {
                const convId = activeConvId ?? settings?.lastConversationId ?? null;
                await aviApi.runPrompt({
                    conversationId: convId,
                    prompt: trimmed,
                    providerId: settings?.activeProviderId ?? null,
                    modelId: settings?.activeModelId ?? null,
                    projectDir: settings?.activeProjectDir ?? null,
                    executionMode: settings?.executionMode ?? null,
                    attachments: [],
                });
                setPrompt('');
                setStatusNote('Sent to avi.');
            }
        } catch (err) {
            setErrorBanner(err instanceof Error ? err.message : String(err));
        } finally {
            setSubmitting(false);
            focusInput();
        }
    }, [activeConvId, activeTaskId, focusInput, prompt, settings, steerRun, submitting]);

    const handleInputKeyDown = (ev: KeyboardEvent<HTMLInputElement>) => {
        if (ev.key === 'Enter' && !ev.shiftKey) {
            ev.preventDefault();
            void handleSubmit();
        } else if (ev.key === 'Escape') {
            ev.preventDefault();
            dismiss();
        }
    };

    const handleExpandToCommand = () => {
        void aviApi.hideQuickChat();
        void aviApi.showCommandWindow();
    };

    const originOffset = initialOffsetForSide(anchorSide);
    const livePreview = streamText.trim().slice(-96);
    const feedbackLine =
        errorBanner ??
        (activeSteerNotice
            ? `Steered: ${activeSteerNotice.text}`
            : livePreview || statusNote || (activeTaskId ? 'Task running, type to steer' : null));

    return (
        <div className="w-screen h-screen p-2.5 flex items-center justify-center bg-transparent select-none">
            <AnimatePresence>
                {visible && (
                    <motion.div
                        initial={{ opacity: 0, scale: 0.92, x: originOffset.x, y: originOffset.y }}
                        animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
                        exit={{ opacity: 0, scale: 0.94, x: originOffset.x, y: originOffset.y }}
                        transition={{ type: 'spring', stiffness: 520, damping: 32, mass: 0.7 }}
                        className="relative w-full avi-popover rounded-[14px] px-3 py-2.5 flex flex-col gap-2"
                    >
                        <span
                            aria-hidden="true"
                            className={cn(
                                'absolute w-2.5 h-2.5 bg-[var(--avi-surface-solid)] border-[var(--avi-border)] pointer-events-none',
                                tailPositionClass(anchorSide)
                            )}
                        />

                        <div className="flex items-center justify-between gap-2">
                            <div className="flex items-center gap-2 min-w-0">
                                <div
                                    ref={orbSlotRef}
                                    className="flex items-center justify-center shrink-0"
                                >
                                    <AviOrb
                                        state={orbState}
                                        size={18}
                                        accentColor={settings?.accentColor}
                                        vx={orbVelocity.vx}
                                        vy={orbVelocity.vy}
                                        hovered={orbHovered}
                                    />
                                </div>
                                <span className="text-[12.5px] font-semibold tracking-tight text-[var(--avi-text)]">
                                    {activeTaskId ? 'Steer avi.' : 'avi.'}
                                </span>
                                {activeTaskId && (
                                    <span className="text-[10px] px-1.5 py-0.5 rounded-full bg-[var(--avi-accent-soft)] text-[var(--avi-accent)] font-medium">
                                        Live
                                    </span>
                                )}
                            </div>
                            <div className="flex items-center gap-0.5">
                                <IconButton
                                    size="sm"
                                    aria-label="Open full command window"
                                    title="Open full window"
                                    onClick={handleExpandToCommand}
                                >
                                    <Maximize2 className="w-3 h-3" />
                                </IconButton>
                                <IconButton
                                    size="sm"
                                    aria-label="Close quick chat"
                                    title="Close (Esc)"
                                    onClick={dismiss}
                                >
                                    <X className="w-3 h-3" />
                                </IconButton>
                            </div>
                        </div>

                        <div className="flex items-center gap-1.5 rounded-[11px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] px-2.5 h-9 focus-within:border-[var(--avi-accent)] transition-colors">
                            <input
                                ref={inputRef}
                                type="text"
                                value={prompt}
                                onChange={(ev) => setPrompt(ev.target.value)}
                                onKeyDown={handleInputKeyDown}
                                placeholder={
                                    activeTaskId
                                        ? 'Steer the running task...'
                                        : 'Ask avi. anything...'
                                }
                                className="flex-1 min-w-0 bg-transparent text-[12.5px] text-[var(--avi-text)] placeholder:text-[var(--avi-text-muted)] outline-none"
                            />
                            <button
                                type="button"
                                disabled={submitting || !prompt.trim()}
                                onClick={() => void handleSubmit()}
                                aria-label="Submit quick chat"
                                className={cn(
                                    'w-6 h-6 rounded-full flex items-center justify-center transition-all shrink-0',
                                    prompt.trim() && !submitting
                                        ? 'bg-[var(--avi-accent)] text-white cursor-pointer hover:brightness-110'
                                        : 'bg-[var(--avi-surface-muted)] text-[var(--avi-text-muted)] opacity-60 cursor-not-allowed'
                                )}
                            >
                                <ArrowUp className="w-3.5 h-3.5" />
                            </button>
                        </div>

                        <div className="flex items-center justify-between gap-2 text-[10.5px] min-h-[16px]">
                            <span
                                className={cn(
                                    'truncate',
                                    errorBanner
                                        ? 'text-[var(--avi-danger)]'
                                        : 'text-[var(--avi-text-secondary)]'
                                )}
                            >
                                {feedbackLine ?? 'Press Enter to send, Esc to dismiss'}
                            </span>
                            <span className="inline-flex items-center gap-0.5 text-[var(--avi-text-muted)] shrink-0">
                                <CornerDownLeft className="w-2.5 h-2.5" />
                                Enter
                            </span>
                        </div>
                    </motion.div>
                )}
            </AnimatePresence>
        </div>
    );
};
