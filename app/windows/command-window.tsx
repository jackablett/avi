import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { subscribeTauriEvent } from '@/shared/tauri-events';
import { AnimatePresence, motion } from 'motion/react';
import { ArrowDown, RefreshCw, X } from 'lucide-react';
import { aviApi } from '@/api/client';
import { isMacPlatform } from '@/shared/shortcuts';
import type { AttachmentInput, ChatMessage, ConversationSummary, ProviderView } from '@/api/types';
import { CommandDialogs } from '@/ui/command/command-dialogs';
import { CommandHeader } from '@/ui/command/command-header';
import { ComposerBar } from '@/ui/command/composer-bar';
import { EmptyStage } from '@/ui/command/empty-stage';
import { HistoryDrawer } from '@/ui/command/history-drawer';
import { MessageFeed } from '@/ui/command/message-feed';
import { useAviSettings } from '@/hooks/use-avi-settings';
import { useCommandStream } from '@/hooks/use-command-stream';
import { useTheme } from '@/hooks/use-theme';
import { useVoiceMode } from '@/hooks/use-voice-mode';

const DRAFT_STORAGE_KEY = 'avi.composerDraft';

const readSavedDraft = (): string => {
    try {
        return window.localStorage.getItem(DRAFT_STORAGE_KEY) ?? '';
    } catch {
        return '';
    }
};

const writeSavedDraft = (value: string): void => {
    try {
        if (value) {
            window.localStorage.setItem(DRAFT_STORAGE_KEY, value);
        } else {
            window.localStorage.removeItem(DRAFT_STORAGE_KEY);
        }
    } catch {}
};

const PROVIDER_DISCOVERY_TIMEOUT_MS = 15000;

const withTimeout = <T,>(promise: Promise<T>, ms: number, label: string): Promise<T> =>
    new Promise<T>((resolve, reject) => {
        const timer = window.setTimeout(() => {
            reject(new Error(`${label} timed out after ${ms}ms`));
        }, ms);
        promise.then(
            (value) => {
                window.clearTimeout(timer);
                resolve(value);
            },
            (err) => {
                window.clearTimeout(timer);
                reject(err);
            }
        );
    });

export const CommandWindow = () => {
    const {
        settings,
        settingsError,
        setSettings,
        refreshSettings,
        patchSettings: updateSettings,
        availableUpdate,
        setAvailableUpdate,
    } = useAviSettings();
    const [providers, setProviders] = useState<ProviderView[]>([]);
    const [conversations, setConversations] = useState<ConversationSummary[]>([]);
    const [activeConvId, setActiveConvId] = useState<string | null>(null);
    const [messages, setMessages] = useState<ChatMessage[]>([]);
    const [prompt, setPrompt] = useState<string>(readSavedDraft);
    const [attachments, setAttachments] = useState<AttachmentInput[]>([]);
    const [showHistory, setShowHistory] = useState(false);
    const [searchQuery, setSearchQuery] = useState('');
    const [searchingChats, setSearchingChats] = useState(false);
    const [pendingDeleteChat, setPendingDeleteChat] = useState<ConversationSummary | null>(null);
    const [deletingChat, setDeletingChat] = useState(false);
    const [pendingClearAllChats, setPendingClearAllChats] = useState(false);
    const [clearingAllChats, setClearingAllChats] = useState(false);
    const [updateDialogOpen, setUpdateDialogOpen] = useState(false);
    const [showVoiceMenu, setShowVoiceMenu] = useState(false);
    const [speechMode, setSpeechMode] = useState(false);
    const [connectingEngines, setConnectingEngines] = useState(true);
    const [engineConnectError, setEngineConnectError] = useState<string | null>(null);

    const [errorBanner, setErrorBanner] = useState<string | null>(null);
    const [discoveringModels, setDiscoveringModels] = useState(false);
    const autoDiscoveredRef = useRef<Set<string>>(new Set());
    const syncedProviderRef = useRef<string | null>(null);
    const restoredLastChatRef = useRef(false);
    const searchQueryRef = useRef('');

    useEffect(() => {
        searchQueryRef.current = searchQuery;
    }, [searchQuery]);

    const loadConversationsList = useCallback(async (query?: string) => {
        const q = (query ?? searchQueryRef.current).trim();
        const list = q ? await aviApi.searchConversations(q) : await aviApi.listConversations();
        setConversations(list);
    }, []);

    const {
        orbState,
        activeTaskId,
        streamText,
        streamThinking,
        streamTools,
        streamUsage,
        pendingPermission,
        activeSteerNotice,
        setPendingPermission,
        resetStream,
        steerRun,
    } = useCommandStream({
        soundEffects: settings?.soundEffects ?? true,
        setActiveConvId,
        setMessages,
        setErrorBanner,
        onConversationUpdated: loadConversationsList,
    });

    const inputRef = useRef<HTMLTextAreaElement | null>(null);
    const scrollRef = useRef<HTMLDivElement | null>(null);
    const pinnedToBottomRef = useRef(true);
    const [showScrollDown, setShowScrollDown] = useState(false);
    const isMac = isMacPlatform();

    const updateScrollState = useCallback(() => {
        const el = scrollRef.current;
        if (!el) return;
        const dist = el.scrollHeight - el.scrollTop - el.clientHeight;
        pinnedToBottomRef.current = dist <= 48;
        const scrollable = el.scrollHeight > el.clientHeight + 28;
        setShowScrollDown(scrollable && dist > 64);
    }, []);

    const scrollToBottom = useCallback((smooth: boolean) => {
        const el = scrollRef.current;
        if (!el) return;
        pinnedToBottomRef.current = true;
        setShowScrollDown(false);
        el.scrollTo({ top: el.scrollHeight, behavior: smooth ? 'smooth' : 'auto' });
    }, []);

    useTheme(settings?.theme, false, settings?.accentColor);

    const refreshProviders = useCallback(async () => {
        setConnectingEngines(true);
        setEngineConnectError(null);
        try {
            const p = await withTimeout(
                aviApi.listProviders(),
                PROVIDER_DISCOVERY_TIMEOUT_MS,
                'Connecting AI engines'
            );
            setProviders(p);
        } catch (err) {
            setEngineConnectError(err instanceof Error ? err.message : String(err));
        } finally {
            setConnectingEngines(false);
        }
    }, []);

    const refreshAll = useCallback(async () => {
        void refreshProviders();
        void loadConversationsList().catch((err) => {
            setErrorBanner(err instanceof Error ? err.message : String(err));
        });
        void aviApi
            .getSpeechMode()
            .then(setSpeechMode)
            .catch(() => {});
    }, [loadConversationsList, refreshProviders]);

    useEffect(() => {
        if (settingsError) {
            setErrorBanner(settingsError);
        }
    }, [settingsError]);

    useEffect(() => {
        if (availableUpdate?.updateAvailable) {
            setUpdateDialogOpen(true);
        }
    }, [availableUpdate?.latestVersion, availableUpdate?.updateAvailable]);

    useEffect(() => {
        void refreshAll();
        const unlisteners = [
            subscribeTauriEvent('avi://providers-updated', () => {
                void aviApi.listProviders().then(setProviders);
            }),
            subscribeTauriEvent('avi://conversations-updated', () => {
                void loadConversationsList();
            }),
            subscribeTauriEvent<boolean>('avi://speech-mode', (ev) => {
                setSpeechMode(ev.payload);
            }),
            subscribeTauriEvent('avi://command-opened', () => {
                window.setTimeout(() => inputRef.current?.focus(), 40);
                void refreshAll();
            }),
            subscribeTauriEvent<AttachmentInput>('avi://annotated-screen', (ev) => {
                setAttachments((prev) => [...prev, ev.payload]);
                window.setTimeout(() => inputRef.current?.focus(), 60);
            }),
            subscribeTauriEvent<string>('avi://notice', (ev) => {
                setErrorBanner(ev.payload);
            }),
            subscribeTauriEvent('avi://reset-completed', () => {
                restoredLastChatRef.current = false;
                setActiveConvId(null);
                setMessages([]);
                setSearchQuery('');
                setPendingDeleteChat(null);
                setPrompt('');
                writeSavedDraft('');
                resetStream();
                setErrorBanner(null);
                setAvailableUpdate(null);
                setUpdateDialogOpen(false);
                void refreshAll();
            }),
        ];

        return () => {
            for (const fn of unlisteners) fn();
        };
    }, [loadConversationsList, refreshAll, resetStream]);

    useEffect(() => {
        const timer = window.setTimeout(() => {
            setSearchingChats(true);
            void loadConversationsList(searchQuery).finally(() => setSearchingChats(false));
        }, 140);
        return () => window.clearTimeout(timer);
    }, [loadConversationsList, searchQuery]);

    useEffect(() => {
        writeSavedDraft(prompt);
    }, [prompt]);

    useEffect(() => {
        if (restoredLastChatRef.current || !settings) return;
        restoredLastChatRef.current = true;
        const targetId = settings.lastConversationId;
        if (!targetId) return;
        if (!conversations.some((c) => c.id === targetId)) return;
        pinnedToBottomRef.current = true;
        setShowScrollDown(false);
        setActiveConvId(targetId);
        void aviApi.getConversationMessages(targetId).then((loaded) => {
            setMessages(loaded);
        });
    }, [conversations, settings]);

    useEffect(() => {
        const rafId = window.requestAnimationFrame(() => {
            const el = scrollRef.current;
            if (!el) return;
            if (pinnedToBottomRef.current) {
                el.scrollTop = el.scrollHeight;
                setShowScrollDown(false);
            } else {
                updateScrollState();
            }
        });
        return () => window.cancelAnimationFrame(rafId);
    }, [messages, streamText, streamThinking, streamTools, pendingPermission, updateScrollState]);

    const usableProviders = useMemo(() => {
        const ready = providers.filter((p) => p.config.enabled && p.status.level === 'ready');
        if (ready.length > 0) return ready;
        return providers.filter((p) => p.config.enabled && p.status.level === 'auth_required');
    }, [providers]);

    const activeProvider = useMemo(() => {
        if (!settings || usableProviders.length === 0) return null;
        return (
            usableProviders.find((p) => p.config.id === settings.activeProviderId) ??
            usableProviders.find((p) => p.config.id === 'agy-cli') ??
            usableProviders[0] ??
            null
        );
    }, [usableProviders, settings]);

    useEffect(() => {
        if (!settings || !activeProvider) return;
        if (settings.activeProviderId !== activeProvider.config.id) {
            if (syncedProviderRef.current === activeProvider.config.id) return;
            syncedProviderRef.current = activeProvider.config.id;
            void updateSettings({
                activeProviderId: activeProvider.config.id,
                activeModelId:
                    activeProvider.config.defaultModel ??
                    activeProvider.config.models[0]?.id ??
                    null,
            });
        } else {
            syncedProviderRef.current = activeProvider.config.id;
        }
    }, [activeProvider, settings, updateSettings]);

    const activeModelId = useMemo(() => {
        if (!activeProvider || !settings) return null;
        const configured = settings.activeModelId;
        if (
            configured &&
            (activeProvider.config.models.length === 0 ||
                activeProvider.config.models.some((m) => m.id === configured))
        ) {
            return configured;
        }
        return (
            activeProvider.config.defaultModel ??
            activeProvider.config.models[0]?.id ??
            configured ??
            null
        );
    }, [activeProvider, settings]);

    const handleSubmitText = useCallback(
        async (textOverride?: string, extraAttachments?: AttachmentInput[]) => {
            const raw = (textOverride ?? prompt).trim();
            const allAttachments = [...attachments, ...(extraAttachments ?? [])];
            if ((!raw && allAttachments.length === 0) || !settings || activeTaskId) return;

            setErrorBanner(null);

            if (raw.startsWith('/ui ')) {
                const topic = raw.slice('/ui '.length).trim();
                if (!topic) return;
                const uiPrompt = `Use avi_render_ui to present an interactive visual card on screen for: ${topic}`;
                setPrompt('');
                await handleSubmitText(uiPrompt);
                return;
            }
            if (raw.startsWith('/spotlight ')) {
                const target = raw.slice('/spotlight '.length).trim();
                setPrompt('');
                try {
                    const matched = await aviApi.annotateDesktopWindow(target, target);
                    if (!matched) {
                        setErrorBanner(`No visible window matching "${target}" found.`);
                    }
                } catch (err) {
                    setErrorBanner(err instanceof Error ? err.message : String(err));
                }
                return;
            }
            if (raw === '/clear') {
                setPrompt('');
                await aviApi.clearCanvasAnnotations();
                await aviApi.returnOrb();
                return;
            }
            if (raw === '/draw') {
                setPrompt('');
                await aviApi.setCanvasInteractive(true);
                return;
            }
            if (raw === '/return') {
                setPrompt('');
                await aviApi.returnOrb();
                return;
            }

            const optimisticUser: ChatMessage = {
                id: `local-${Date.now()}`,
                conversationId: activeConvId ?? 'pending',
                role: 'user',
                content: raw,
                thinking: null,
                providerId: activeProvider?.config.id ?? null,
                modelId: activeModelId,
                tools: [],
                attachments: allAttachments,
                usage: null,
                createdAt: new Date().toISOString(),
            };

            pinnedToBottomRef.current = true;
            setShowScrollDown(false);
            setMessages((prev) => [...prev, optimisticUser]);
            if (!textOverride) setPrompt('');
            setAttachments([]);

            try {
                await aviApi.runPrompt({
                    conversationId: activeConvId,
                    prompt: raw,
                    providerId: activeProvider?.config.id ?? null,
                    modelId: activeModelId,
                    projectDir: settings.activeProjectDir,
                    executionMode: settings.executionMode,
                    attachments: allAttachments,
                });
            } catch (err) {
                setErrorBanner(err instanceof Error ? err.message : String(err));
            }
        },
        [activeConvId, activeModelId, activeProvider, activeTaskId, attachments, prompt, settings]
    );

    const voice = useVoiceMode({
        enabled: settings?.voice.inputEnabled ?? true,
        onTranscript: (text, autoSend) => {
            if (autoSend) {
                void handleSubmitText(text);
            } else {
                setPrompt((prev) => (prev ? `${prev} ${text}` : text));
            }
        },
        onError: (msg) => {
            setErrorBanner(msg);
            if (speechMode) {
                void aviApi.setSpeechMode(false);
            }
        },
    });

    useEffect(() => {
        if (!speechMode && voice.listening) {
            voice.stop();
        }
    }, [speechMode, voice]);

    useEffect(() => {
        const onKeyDown = (ev: KeyboardEvent) => {
            if (ev.key === 'Escape') {
                ev.preventDefault();
                if (showVoiceMenu) {
                    setShowVoiceMenu(false);
                    return;
                }
                if (showHistory) {
                    setShowHistory(false);
                    return;
                }
                if (voice.listening) {
                    voice.stop();
                    void aviApi.setSpeechMode(false);
                    return;
                }
                void aviApi.hideCommandWindow();
            } else if ((ev.metaKey || ev.ctrlKey) && ev.key === '.') {
                if (activeTaskId) {
                    ev.preventDefault();
                    void aviApi.cancelTask(activeTaskId);
                }
            } else if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === 'n') {
                ev.preventDefault();
                setActiveConvId(null);
                setMessages([]);
                setErrorBanner(null);
                void updateSettings({ lastConversationId: null });
                window.setTimeout(() => inputRef.current?.focus(), 20);
            } else if ((ev.metaKey || ev.ctrlKey) && ev.key === ',') {
                ev.preventDefault();
                void aviApi.openSettingsWindow();
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [activeTaskId, showHistory, showVoiceMenu, updateSettings, voice]);

    const runModelDiscovery = useCallback(
        async (providerId: string, silent: boolean) => {
            setDiscoveringModels(true);
            try {
                const models = await aviApi.discoverProviderModels(providerId);
                const [nextProviders, nextSettings] = await Promise.all([
                    aviApi.listProviders(),
                    aviApi.getSettings(),
                ]);
                setProviders(nextProviders);
                setSettings(nextSettings);
                const updated = nextProviders.find((p) => p.config.id === providerId);
                const nextModel =
                    updated?.config.defaultModel ??
                    (nextSettings.activeModelId &&
                    updated?.config.models.some((m) => m.id === nextSettings.activeModelId)
                        ? nextSettings.activeModelId
                        : models[0]?.id) ??
                    null;
                if (nextModel && nextModel !== nextSettings.activeModelId) {
                    const merged = { ...nextSettings, activeModelId: nextModel };
                    setSettings(merged);
                    await aviApi.saveSettings(merged);
                }
            } catch (err) {
                if (!silent) {
                    setErrorBanner(err instanceof Error ? err.message : String(err));
                }
            } finally {
                setDiscoveringModels(false);
            }
        },
        [setSettings]
    );

    useEffect(() => {
        if (!activeProvider) return;
        const { config, capabilities, hasSecret } = activeProvider;
        if (
            config.enabled &&
            capabilities.modelDiscovery &&
            (!config.requiresApiKey || hasSecret) &&
            config.models.length === 0 &&
            !discoveringModels &&
            !autoDiscoveredRef.current.has(config.id)
        ) {
            autoDiscoveredRef.current.add(config.id);
            void runModelDiscovery(config.id, true);
        }
    }, [activeProvider, discoveringModels, runModelDiscovery]);

    const handleDiscoverModels = async () => {
        if (!activeProvider || discoveringModels) return;
        await runModelDiscovery(activeProvider.config.id, false);
    };

    const providerOptions =
        usableProviders.length > 0
            ? usableProviders.map((p) => ({ value: p.config.id, label: p.config.name }))
            : [{ value: '', label: 'No ready engine (open Settings)' }];

    const modelOptions =
        activeProvider && activeProvider.config.models.length > 0
            ? activeProvider.config.models.map((m) => ({ value: m.id, label: m.name }))
            : activeProvider?.config.defaultModel
              ? [
                    {
                        value: activeProvider.config.defaultModel,
                        label: activeProvider.config.defaultModel,
                    },
                ]
              : [
                    {
                        value: '',
                        label: discoveringModels ? 'Discovering models...' : 'Auto-select default',
                    },
                ];

    const workspaceLabel = settings?.activeProjectDir
        ? settings.activeProjectDir.split('/').pop() || settings.activeProjectDir
        : 'No workspace selected';

    const starterChips = [
        activeProvider?.capabilities.workingDirectory
            ? {
                  label: 'Summarize',
                  action: () =>
                      void handleSubmitText(
                          'Summarize the files and architecture in this project directory.'
                      ),
              }
            : {
                  label: 'Quick chat',
                  action: () => inputRef.current?.focus(),
              },
        {
            label: 'Desktop card',
            action: () => {
                setPrompt('/ui ');
                inputRef.current?.focus();
            },
        },
        ...(settings?.privacy.allowClipboardContext
            ? [
                  {
                      label: 'Clipboard',
                      action: () => {
                          void aviApi
                              .captureClipboardContext()
                              .then((att) =>
                                  handleSubmitText(
                                      'Review or explain the attached clipboard content.',
                                      [att]
                                  )
                              )
                              .catch((err) =>
                                  setErrorBanner(err instanceof Error ? err.message : String(err))
                              );
                      },
                  },
              ]
            : []),
        {
            label: 'Annotate',
            action: () => void aviApi.setCanvasInteractive(true),
        },
    ];

    const handleRetryEngines = useCallback(() => {
        void refreshSettings();
        void refreshProviders();
    }, [refreshProviders, refreshSettings]);

    const handleFocusInput = useCallback(() => {
        inputRef.current?.focus();
    }, []);

    const handleToggleHistory = useCallback(() => {
        setShowHistory((h) => !h);
    }, []);

    const handleToggleVoiceMenu = useCallback(() => {
        setShowVoiceMenu((v) => !v);
    }, []);

    const handleCloseVoiceMenu = useCallback(() => {
        setShowVoiceMenu(false);
    }, []);

    const handleOpenUpdate = useCallback(() => {
        setUpdateDialogOpen(true);
    }, []);

    const handleResolvePermission = useCallback(
        (reqId: string, optId: string) => {
            void aviApi.resolvePermission(reqId, optId);
            setPendingPermission(null);
        },
        [setPendingPermission]
    );

    const handleRetryLast = useCallback(() => {
        const lastUser = [...messages].reverse().find((m) => m.role === 'user');
        if (lastUser) void handleSubmitText(lastUser.content);
    }, [handleSubmitText, messages]);

    return (
        <div className="w-screen h-screen flex flex-col bg-transparent text-[var(--avi-text)] overflow-hidden relative">
            <CommandHeader
                isMac={isMac}
                showHistory={showHistory}
                discoveringModels={discoveringModels || connectingEngines}
                orbState={orbState}
                settings={settings}
                activeProvider={activeProvider}
                showVoiceMenu={showVoiceMenu}
                speechMode={speechMode}
                voiceListening={voice.listening}
                availableUpdate={availableUpdate}
                onOpenUpdate={handleOpenUpdate}
                onToggleHistory={handleToggleHistory}
                onToggleVoiceMenu={handleToggleVoiceMenu}
                onCloseVoiceMenu={handleCloseVoiceMenu}
                onToggleSpokenReplies={(next) => {
                    if (!settings) return;
                    void updateSettings({
                        voice: { ...settings.voice, spokenResponses: next },
                    });
                }}
                onNewChat={() => {
                    setActiveConvId(null);
                    setMessages([]);
                    setErrorBanner(null);
                    void updateSettings({ lastConversationId: null });
                    window.setTimeout(() => inputRef.current?.focus(), 20);
                }}
            />

            <div className="flex-1 min-h-0 flex relative bg-[var(--avi-content-bg)]">
                <HistoryDrawer
                    open={showHistory}
                    conversations={conversations}
                    activeConvId={activeConvId}
                    searchQuery={searchQuery}
                    searching={searchingChats}
                    onSearchChange={setSearchQuery}
                    onSelect={(conv) => {
                        pinnedToBottomRef.current = true;
                        setShowScrollDown(false);
                        setActiveConvId(conv.id);
                        void updateSettings({ lastConversationId: conv.id });
                        void aviApi.getConversationMessages(conv.id).then(setMessages);
                        window.setTimeout(() => inputRef.current?.focus(), 20);
                    }}
                    onRename={async (id, title) => {
                        try {
                            await aviApi.renameConversation(id, title);
                            await loadConversationsList();
                        } catch (err) {
                            setErrorBanner(err instanceof Error ? err.message : String(err));
                        }
                    }}
                    onRequestDelete={(conv) => {
                        setPendingDeleteChat(conv);
                    }}
                    onRequestClearAll={() => {
                        setPendingClearAllChats(true);
                    }}
                />

                <div className="flex-1 min-w-0 flex flex-col">
                    <div className="flex-1 min-h-0 relative flex flex-col">
                        <div
                            ref={scrollRef}
                            onScroll={updateScrollState}
                            className="flex-1 overflow-y-auto avi-scroll px-5 py-6"
                        >
                            <div className="max-w-[700px] mx-auto w-full flex flex-col gap-6 min-h-full">
                                {messages.length === 0 && !activeTaskId && (
                                    <EmptyStage
                                        discoveringModels={discoveringModels || connectingEngines}
                                        settings={settings}
                                        activeProvider={activeProvider}
                                        workspaceLabel={workspaceLabel}
                                        starterChips={starterChips}
                                        onFocusInput={handleFocusInput}
                                    />
                                )}

                                <MessageFeed
                                    messages={messages}
                                    activeTaskId={activeTaskId}
                                    streamText={streamText}
                                    streamThinking={streamThinking}
                                    streamTools={streamTools}
                                    streamUsage={streamUsage}
                                    pendingPermission={pendingPermission}
                                    accentColor={settings?.accentColor}
                                    onResolvePermission={handleResolvePermission}
                                    onRetryLast={handleRetryLast}
                                />

                                {(connectingEngines || engineConnectError) && (
                                    <div className="rounded-[10px] px-3.5 py-2 text-xs bg-[var(--avi-surface-elevated)] border border-[var(--avi-border)] text-[var(--avi-text-secondary)] flex items-center justify-between gap-2">
                                        <div className="flex items-center gap-2 min-w-0">
                                            <span
                                                className={`w-2 h-2 rounded-full shrink-0 ${
                                                    engineConnectError
                                                        ? 'bg-[var(--avi-warning)]'
                                                        : 'bg-[var(--avi-accent)] animate-pulse'
                                                }`}
                                            />
                                            <span className="truncate">
                                                {engineConnectError
                                                    ? engineConnectError
                                                    : 'Connecting AI engines in background...'}
                                            </span>
                                        </div>
                                        {engineConnectError && (
                                            <button
                                                type="button"
                                                onClick={handleRetryEngines}
                                                className="inline-flex items-center gap-1 px-2 py-1 rounded-[6px] text-[11px] font-medium bg-[var(--avi-surface)] border border-[var(--avi-border)] text-[var(--avi-text)] hover:brightness-110 cursor-pointer shrink-0"
                                            >
                                                <RefreshCw className="w-3 h-3" />
                                                <span>Retry</span>
                                            </button>
                                        )}
                                    </div>
                                )}

                                {errorBanner && (
                                    <div className="rounded-[10px] px-3.5 py-2.5 text-xs bg-[var(--avi-surface-elevated)] border border-[var(--avi-border)] text-[var(--avi-text)] flex items-center justify-between gap-2">
                                        <div className="flex items-center gap-2.5 min-w-0">
                                            <span className="w-2 h-2 rounded-[1px] bg-[var(--avi-danger)] shrink-0" />
                                            <span className="selectable break-words">
                                                {errorBanner}
                                            </span>
                                        </div>
                                        <button
                                            type="button"
                                            aria-label="Dismiss error"
                                            onClick={() => setErrorBanner(null)}
                                            className="p-0.5 text-[var(--avi-text-muted)] hover:text-[var(--avi-text)] cursor-pointer shrink-0"
                                        >
                                            <X className="w-3.5 h-3.5" />
                                        </button>
                                    </div>
                                )}
                            </div>
                        </div>

                        <AnimatePresence>
                            {showScrollDown && (
                                <motion.button
                                    type="button"
                                    initial={{ opacity: 0, y: 8, scale: 0.94 }}
                                    animate={{ opacity: 1, y: 0, scale: 1 }}
                                    exit={{ opacity: 0, y: 8, scale: 0.94 }}
                                    transition={{ type: 'spring', stiffness: 420, damping: 32 }}
                                    onClick={() => scrollToBottom(true)}
                                    aria-label="Scroll to bottom"
                                    className="avi-popover absolute bottom-3 left-1/2 -translate-x-1/2 z-20 h-7 px-3 rounded-full inline-flex items-center gap-1.5 text-[11px] font-medium text-[var(--avi-text)] hover:brightness-105 cursor-pointer"
                                >
                                    {activeTaskId && (
                                        <span className="w-1.5 h-1.5 rounded-[1px] bg-[var(--avi-accent)] animate-pulse" />
                                    )}
                                    <ArrowDown className="w-3 h-3" />
                                    <span>
                                        {activeTaskId ? 'Streaming below' : 'Scroll to bottom'}
                                    </span>
                                </motion.button>
                            )}
                        </AnimatePresence>
                    </div>

                    <div className="shrink-0">
                        <ComposerBar
                            prompt={prompt}
                            onPromptChange={setPrompt}
                            attachments={attachments}
                            onRemoveAttachment={(idx) =>
                                setAttachments((prev) => prev.filter((_, i) => i !== idx))
                            }
                            inputRef={inputRef}
                            activeProvider={activeProvider}
                            providerOptions={providerOptions}
                            activeModelId={activeModelId}
                            modelOptions={modelOptions}
                            discoveringModels={discoveringModels}
                            onChangeProvider={(nextId) => {
                                if (!nextId) return;
                                const nextProv = usableProviders.find(
                                    (p) => p.config.id === nextId
                                );
                                void updateSettings({
                                    activeProviderId: nextId,
                                    activeModelId:
                                        nextProv?.config.defaultModel ??
                                        nextProv?.config.models[0]?.id ??
                                        null,
                                });
                            }}
                            onChangeModel={(val) => void updateSettings({ activeModelId: val })}
                            onDiscoverModels={() => void handleDiscoverModels()}
                            settings={settings}
                            activeTaskId={activeTaskId}
                            activeSteerNotice={activeSteerNotice}
                            listening={voice.listening}
                            voiceStatus={voice.status}
                            partialTranscript={voice.partialTranscript}
                            audioLevel={voice.audioLevel}
                            onStopListening={() => {
                                voice.stop();
                                void aviApi.setSpeechMode(false);
                            }}
                            onStartDictation={() => voice.start(false)}
                            onSubmit={() => void handleSubmitText()}
                            onSteer={(mode) => {
                                const text = prompt.trim();
                                if (mode !== 'cancel' && !text) return;
                                setPrompt('');
                                void steerRun(mode, text);
                            }}
                            onCancel={() => {
                                if (activeTaskId) void steerRun('cancel', '');
                            }}
                            onSelectProject={() => {
                                void openDialog({
                                    directory: true,
                                    multiple: false,
                                    title: 'Select project workspace',
                                }).then((selected) => {
                                    if (typeof selected === 'string') {
                                        void updateSettings({ activeProjectDir: selected });
                                    }
                                });
                            }}
                            onClearProject={() => void updateSettings({ activeProjectDir: null })}
                            onAttachClipboard={() => {
                                void aviApi
                                    .captureClipboardContext()
                                    .then((att) => setAttachments((prev) => [...prev, att]))
                                    .catch((err) =>
                                        setErrorBanner(
                                            err instanceof Error ? err.message : String(err)
                                        )
                                    );
                            }}
                            onAttachScreen={() => {
                                void aviApi
                                    .captureScreenContext(false)
                                    .then((att) => setAttachments((prev) => [...prev, att]))
                                    .catch((err) =>
                                        setErrorBanner(
                                            err instanceof Error ? err.message : String(err)
                                        )
                                    );
                            }}
                        />
                    </div>
                </div>
            </div>

            <CommandDialogs
                accentColor={settings?.accentColor}
                pendingDeleteChat={pendingDeleteChat}
                deletingChat={deletingChat}
                pendingClearAllChats={pendingClearAllChats}
                clearingAllChats={clearingAllChats}
                availableUpdate={updateDialogOpen ? availableUpdate : null}
                onCancelDelete={() => {
                    if (!deletingChat) setPendingDeleteChat(null);
                }}
                onConfirmDelete={() => {
                    if (!pendingDeleteChat) return;
                    const targetId = pendingDeleteChat.id;
                    setDeletingChat(true);
                    void aviApi
                        .deleteConversation(targetId)
                        .then(async () => {
                            if (activeConvId === targetId) {
                                setActiveConvId(null);
                                setMessages([]);
                                await updateSettings({ lastConversationId: null });
                            }
                            await loadConversationsList();
                            setPendingDeleteChat(null);
                        })
                        .catch((err) => {
                            setErrorBanner(err instanceof Error ? err.message : String(err));
                        })
                        .finally(() => {
                            setDeletingChat(false);
                        });
                }}
                onCancelClearAll={() => {
                    if (!clearingAllChats) setPendingClearAllChats(false);
                }}
                onConfirmClearAll={() => {
                    setClearingAllChats(true);
                    void aviApi
                        .clearAllConversations()
                        .then(async () => {
                            setActiveConvId(null);
                            setMessages([]);
                            setSearchQuery('');
                            await updateSettings({ lastConversationId: null });
                            await loadConversationsList();
                            setPendingClearAllChats(false);
                        })
                        .catch((err) => {
                            setErrorBanner(err instanceof Error ? err.message : String(err));
                        })
                        .finally(() => {
                            setClearingAllChats(false);
                        });
                }}
                onCloseUpdate={() => setUpdateDialogOpen(false)}
                onSkipUpdateVersion={(version) => {
                    if (!settings) return;
                    setAvailableUpdate(null);
                    setUpdateDialogOpen(false);
                    void updateSettings({
                        updates: { ...settings.updates, skippedVersion: version },
                    });
                }}
            />
        </div>
    );
};
