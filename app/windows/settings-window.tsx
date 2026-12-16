import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { subscribeTauriEvent } from '@/shared/tauri-events';
import { AnimatePresence, motion } from 'motion/react';
import { MousePointer, PanelLeft, Shield, Sliders, Sparkles, Terminal } from 'lucide-react';
import { aviApi } from '@/api/client';
import { isMacPlatform } from '@/shared/shortcuts';
import type {
    AppSettings,
    AppUpdateInfo,
    AuditLogEntry,
    McpServerConfig,
    PermissionAuditStatus,
    ProviderView,
} from '@/api/types';
import { AviOrb } from '@/ui/components/avi-orb';
import { AviSplash } from '@/ui/components/avi-splash';
import { UpdateDialog } from '@/ui/components/update-dialog';
import { AlertDialog } from '@/ui/controls/alert-dialog';
import { Button, IconButton } from '@/ui/controls/button';
import { SurfaceCard } from '@/ui/controls/section-card';
import { useAviSettings } from '@/hooks/use-avi-settings';
import { useTheme } from '@/hooks/use-theme';
import { CursorSection } from '@/ui/settings/cursor-section';
import { GeneralSection } from '@/ui/settings/general-section';
import { IntegrationsSection } from '@/ui/settings/integrations-section';
import { PrivacySection } from '@/ui/settings/privacy-section';
import { ProvidersSection } from '@/ui/settings/providers-section';
import { ShortcutsSection, VoiceSection } from '@/ui/settings/voice-shortcuts-section';

type SettingsSection = 'general' | 'companion' | 'engine' | 'trust';

const NAV_ITEMS: { id: SettingsSection; label: string; icon: ReactNode }[] = [
    { id: 'general', label: 'General', icon: <Sliders className="w-3.5 h-3.5" /> },
    { id: 'companion', label: 'Companion & UI', icon: <MousePointer className="w-3.5 h-3.5" /> },
    { id: 'engine', label: 'AI Engines & MCP', icon: <Terminal className="w-3.5 h-3.5" /> },
    { id: 'trust', label: 'Voice & Trust', icon: <Shield className="w-3.5 h-3.5" /> },
];

export const SettingsWindow = () => {
    const [section, setSection] = useState<SettingsSection>('general');
    const [showSidebar, setShowSidebar] = useState(() => window.innerWidth >= 680);

    useEffect(() => {
        const onResize = () => {
            if (window.innerWidth < 660) {
                setShowSidebar(false);
            }
        };
        window.addEventListener('resize', onResize);
        return () => window.removeEventListener('resize', onResize);
    }, []);
    const { settings, patchSettings: savePatch, refreshSettings } = useAviSettings();
    const [providers, setProviders] = useState<ProviderView[]>([]);
    const [mcpServers, setMcpServers] = useState<McpServerConfig[]>([]);
    const [permissions, setPermissions] = useState<PermissionAuditStatus | null>(null);
    const [auditLog, setAuditLog] = useState<AuditLogEntry[]>([]);
    const [voices, setVoices] = useState<string[]>([]);
    const [notice, setNotice] = useState<string | null>(null);
    const [confirmReset, setConfirmReset] = useState(false);
    const [resetting, setResetting] = useState(false);
    const [updateInfo, setUpdateInfo] = useState<AppUpdateInfo | null>(null);
    const [checkingUpdates, setCheckingUpdates] = useState(false);
    const [promptUpdate, setPromptUpdate] = useState<AppUpdateInfo | null>(null);
    const [initialLoaded, setInitialLoaded] = useState(false);
    const isMac = isMacPlatform();

    useTheme(settings?.theme, false, settings?.accentColor);

    const refresh = useCallback(async () => {
        try {
            const [p, m, perm, log, v, upd] = await Promise.all([
                aviApi.listProviders(),
                aviApi.listMcpServers(),
                aviApi.checkOsPermissions(),
                aviApi.listAuditLog(),
                aviApi.listSystemVoices(),
                aviApi.getAppUpdateState(),
            ]);
            setProviders(p);
            setMcpServers(m);
            setPermissions(perm);
            setAuditLog(log);
            setVoices(v);
            setUpdateInfo(upd);
        } finally {
            setInitialLoaded(true);
        }
    }, []);

    useEffect(() => {
        void refresh();
        const unlisteners = [
            subscribeTauriEvent('avi://providers-updated', () => {
                void aviApi.listProviders().then(setProviders);
            }),
            subscribeTauriEvent<AppUpdateInfo>('avi://update-available', (ev) => {
                setUpdateInfo(ev.payload);
            }),
            subscribeTauriEvent('avi://reset-completed', () => {
                setResetting(false);
                setConfirmReset(false);
                setPromptUpdate(null);
                setSection('general');
                setNotice(null);
                void refreshSettings();
                void refresh();
            }),
        ];
        return () => {
            for (const fn of unlisteners) fn();
        };
    }, [refresh, refreshSettings]);

    const voiceLanguage = settings?.voice.language;
    useEffect(() => {
        if (!voiceLanguage) return;
        void aviApi
            .listSystemVoices(voiceLanguage)
            .then(setVoices)
            .catch(() => {});
    }, [voiceLanguage]);

    const showNotice = (msg: string) => {
        setNotice(msg);
        window.setTimeout(() => setNotice(null), 3200);
    };

    const patchSettings = async (patch: Partial<AppSettings>) => {
        try {
            await savePatch(patch);
            showNotice('Saved');
        } catch (err) {
            showNotice(err instanceof Error ? err.message : String(err));
        }
    };

    const launchDemoCard = async () => {
        if (!settings) return;
        await aviApi.pushGenerativeCard({
            id: `demo-${Date.now()}`,
            title: 'avi. Generative UI',
            subtitle: 'Interactive desktop overlay card',
            x: 0,
            y: 0,
            width: 340,
            pinned: false,
            expanded: false,
            tone: 'accent',
            expiresAtMs: null,
            createdAtMs: Date.now(),
            blocks: [
                {
                    kind: 'note',
                    text: 'Hover any desktop card to drag, pin, expand, check items, or run verified actions.',
                    tone: 'accent',
                },
                {
                    kind: 'bars',
                    unit: 'ms',
                    bars: [
                        { label: 'AGY ACP Warm', value: 180, tone: 'accent' },
                        { label: 'Safety Check', value: 4, tone: 'success' },
                    ],
                },
                {
                    kind: 'list',
                    checkable: true,
                    items: ['Pin card to keep visible', 'Drag header to reposition cleanly'],
                },
                {
                    kind: 'button',
                    label: 'Ask AGY CLI about my screen',
                    action: {
                        do: 'ask',
                        value: 'Look at my open windows and summarize what I am working on.',
                    },
                },
            ],
        });
        showNotice('Opened interactive Generative UI card on desktop');
    };

    if (!settings || !initialLoaded) {
        return (
            <AviSplash
                state="thinking"
                status="Loading settings"
                accentColor={settings?.accentColor}
            />
        );
    }

    return (
        <div className="w-screen h-screen flex flex-col bg-transparent text-[var(--avi-text)] overflow-hidden">
            <header
                data-tauri-drag-region
                className={`h-8 pr-2.5 border-b border-[var(--avi-border)] bg-[var(--avi-toolbar-bg)] flex items-center justify-between gap-3 shrink-0 ${
                    isMac ? 'pl-[82px]' : 'pl-2.5'
                }`}
            >
                <div data-tauri-drag-region className="flex items-center gap-1.5 min-w-0">
                    <IconButton
                        size="sm"
                        active={showSidebar}
                        aria-label="Toggle settings sidebar"
                        onClick={() => setShowSidebar((v) => !v)}
                        title="Sidebar"
                    >
                        <PanelLeft className="w-3.5 h-3.5" />
                    </IconButton>

                    <span className="w-px h-3 bg-[var(--avi-border)] mx-0.5 shrink-0" />

                    <div
                        data-tauri-drag-region
                        className="flex items-center gap-1.5 select-none pointer-events-none"
                    >
                        <AviOrb state="idle" size={15} accentColor={settings.accentColor} />
                        <span className="text-[13.5px] leading-none font-display font-bold tracking-tight text-[var(--avi-text)]">
                            avi.
                        </span>
                        <span className="text-[11.5px] leading-none text-[var(--avi-text-muted)] font-medium ml-0.5">
                            Settings
                        </span>
                    </div>
                </div>

                <div data-tauri-drag-region className="flex items-center gap-2 shrink-0">
                    {notice && (
                        <span className="px-2 py-0.5 rounded-[6px] text-[11px] font-medium bg-[var(--avi-accent-soft)] text-[var(--avi-accent)]">
                            {notice}
                        </span>
                    )}
                </div>
            </header>

            <div className="flex-1 min-h-0 flex relative bg-[var(--avi-content-bg)]">
                <AnimatePresence initial={false}>
                    {showSidebar && (
                        <motion.aside
                            initial={{ width: 0, opacity: 0 }}
                            animate={{ width: 216, opacity: 1 }}
                            exit={{ width: 0, opacity: 0 }}
                            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
                            className="border-r border-[var(--avi-border)] bg-[var(--avi-toolbar-bg)] overflow-hidden shrink-0 h-full"
                        >
                            <div className="w-[216px] h-full p-2.5 flex flex-col justify-between">
                                <div className="flex flex-col gap-2">
                                    <div className="px-2 pt-0.5 pb-1 border-b border-[var(--avi-border)]">
                                        <span className="text-xs font-medium text-[var(--avi-text-secondary)]">
                                            Settings
                                        </span>
                                    </div>
                                    <nav className="flex flex-col gap-0.5">
                                        {NAV_ITEMS.map((item) => {
                                            const active = section === item.id;
                                            return (
                                                <button
                                                    key={item.id}
                                                    type="button"
                                                    onClick={() => setSection(item.id)}
                                                    className={`flex items-center justify-between gap-2 px-2.5 h-8 rounded-[7px] text-[12.5px] transition-colors cursor-pointer text-left ${
                                                        active
                                                            ? 'bg-[var(--avi-accent-soft)] text-[var(--avi-text)] font-medium'
                                                            : 'text-[var(--avi-text-secondary)] hover:bg-[var(--avi-surface-hover)] hover:text-[var(--avi-text)]'
                                                    }`}
                                                >
                                                    <span className="flex items-center gap-2.5 min-w-0 truncate">
                                                        {item.icon}
                                                        <span className="truncate">
                                                            {item.label}
                                                        </span>
                                                    </span>
                                                    {active && (
                                                        <span
                                                            className="w-1.5 h-1.5 rounded-[1px] shrink-0"
                                                            style={{
                                                                backgroundColor:
                                                                    'var(--avi-accent)',
                                                            }}
                                                        />
                                                    )}
                                                </button>
                                            );
                                        })}
                                    </nav>
                                </div>

                                <div className="px-2.5 pt-2 border-t border-[var(--avi-border)] text-[10px] text-[var(--avi-text-muted)]">
                                    <span className="font-display font-bold text-[var(--avi-text-secondary)]">
                                        avi.
                                    </span>{' '}
                                    {updateInfo && (
                                        <span className="font-pixel">
                                            v{updateInfo.currentVersion}
                                        </span>
                                    )}{' '}
                                    · Jack Ablett
                                </div>
                            </div>
                        </motion.aside>
                    )}
                </AnimatePresence>

                <main className="flex-1 flex flex-col min-w-0 bg-[var(--avi-content-bg)] overflow-hidden">
                    <div className="flex-1 overflow-y-auto avi-scroll px-5 sm:px-8 py-6">
                        <AnimatePresence mode="wait" initial={false}>
                            <motion.div
                                key={section}
                                initial={{ opacity: 0, y: 6 }}
                                animate={{ opacity: 1, y: 0 }}
                                exit={{ opacity: 0, y: -4 }}
                                transition={{ duration: 0.14, ease: [0.22, 1, 0.36, 1] }}
                                className="max-w-[660px] mx-auto w-full"
                            >
                                {section === 'general' && (
                                    <GeneralSection
                                        settings={settings}
                                        updateInfo={updateInfo}
                                        checkingUpdates={checkingUpdates}
                                        onPatch={patchSettings}
                                        onUpdateInfo={setUpdateInfo}
                                        onCheckingUpdates={setCheckingUpdates}
                                        onPromptUpdate={setPromptUpdate}
                                        onRequestReset={() => setConfirmReset(true)}
                                        onNotice={showNotice}
                                    />
                                )}

                                {section === 'companion' && (
                                    <>
                                        <div className="mb-6">
                                            <CursorSection
                                                settings={settings}
                                                onPatch={patchSettings}
                                            />
                                        </div>
                                        <SurfaceCard className="mb-0 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                                            <div className="min-w-0">
                                                <div className="text-[13px] font-medium">
                                                    Generative UI &amp; screen overlay
                                                </div>
                                                <div className="text-[11.5px] text-[var(--avi-text-secondary)] mt-0.5 leading-relaxed">
                                                    Launch an interactive card or draw freehand
                                                    callouts across your display.
                                                </div>
                                            </div>
                                            <div className="flex items-center gap-1.5 flex-wrap shrink-0">
                                                <Button
                                                    variant="primary"
                                                    size="sm"
                                                    icon={<Sparkles className="w-3.5 h-3.5" />}
                                                    onClick={() => void launchDemoCard()}
                                                >
                                                    Demo card
                                                </Button>
                                                <Button
                                                    size="sm"
                                                    onClick={() =>
                                                        void aviApi.setCanvasInteractive(true)
                                                    }
                                                >
                                                    Draw
                                                </Button>
                                                <Button
                                                    size="sm"
                                                    onClick={() =>
                                                        void aviApi.clearCanvasAnnotations()
                                                    }
                                                >
                                                    Clear
                                                </Button>
                                            </div>
                                        </SurfaceCard>
                                    </>
                                )}

                                {section === 'engine' && (
                                    <>
                                        <div className="mb-8 pb-6 border-b border-[var(--avi-border)]">
                                            <ProvidersSection
                                                providers={providers}
                                                accentColor={settings.accentColor}
                                                onRefresh={async () => {
                                                    setProviders(await aviApi.listProviders());
                                                }}
                                                onNotice={showNotice}
                                            />
                                        </div>
                                        <IntegrationsSection
                                            mcpServers={mcpServers}
                                            accentColor={settings.accentColor}
                                            onRefreshMcp={async () => {
                                                setMcpServers(await aviApi.listMcpServers());
                                            }}
                                            onNotice={showNotice}
                                        />
                                    </>
                                )}

                                {section === 'trust' && (
                                    <>
                                        <div className="mb-6">
                                            <VoiceSection
                                                settings={settings}
                                                voices={voices}
                                                onPatch={patchSettings}
                                            />
                                        </div>
                                        <div className="mb-6">
                                            <ShortcutsSection
                                                settings={settings}
                                                onPatch={patchSettings}
                                            />
                                        </div>
                                        <PrivacySection
                                            settings={settings}
                                            permissions={permissions}
                                            auditLog={auditLog}
                                            onPatch={patchSettings}
                                            onUpdatePermissions={setPermissions}
                                            onNotice={showNotice}
                                        />
                                    </>
                                )}
                            </motion.div>
                        </AnimatePresence>
                    </div>
                </main>
            </div>

            <AlertDialog
                open={confirmReset}
                danger
                busy={resetting}
                accentColor={settings.accentColor}
                title="Reset avi.?"
                description="Clear all saved conversations, settings, MCP servers, and OS Keychain credentials, then restart into onboarding. This cannot be undone."
                confirmLabel={resetting ? 'Resetting...' : 'Reset & log out'}
                onCancel={() => {
                    if (!resetting) setConfirmReset(false);
                }}
                onConfirm={() => {
                    setResetting(true);
                    void aviApi
                        .resetApp()
                        .then(() => {
                            setResetting(false);
                            setConfirmReset(false);
                            setSection('general');
                        })
                        .catch((err) => {
                            setResetting(false);
                            setConfirmReset(false);
                            showNotice(err instanceof Error ? err.message : String(err));
                        });
                }}
            />

            <UpdateDialog
                update={promptUpdate}
                accentColor={settings.accentColor}
                onClose={() => setPromptUpdate(null)}
                onSkipVersion={(version) => {
                    void patchSettings({
                        updates: { ...settings.updates, skippedVersion: version },
                    });
                }}
                onInstalled={(msg) => showNotice(msg)}
            />
        </div>
    );
};
