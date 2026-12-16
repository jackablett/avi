import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { AnimatePresence, motion } from 'motion/react';
import { ArrowLeft, ArrowRight, Sparkles } from 'lucide-react';
import { aviApi } from '@/api/client';
import type { AppSettings, AppStateKind, PermissionAuditStatus, ProviderView } from '@/api/types';
import { isMacPlatform } from '@/shared/shortcuts';
import { playSound } from '@/shared/sounds';
import { subscribeTauriEvent } from '@/shared/tauri-events';
import { AviOrb } from '@/ui/components/avi-orb';
import { AviSplash } from '@/ui/components/avi-splash';
import { Button } from '@/ui/controls/button';
import {
    CompanionStep,
    EngineStep,
    PermissionsStep,
    ReadyStep,
    WelcomeStep,
    type KeyProviderId,
} from '@/ui/onboarding/onboarding-steps';
import { useAviSettings } from '@/hooks/use-avi-settings';
import { useTheme } from '@/hooks/use-theme';

const STEP_LABELS = ['Welcome', 'Companion', 'Engine', 'Permissions', 'Ready'];

export const OnboardingWindow = () => {
    const [step, setStep] = useState(0);
    const [direction, setDirection] = useState(1);
    const { settings, patchSettings, refreshSettings } = useAviSettings();
    const [providers, setProviders] = useState<ProviderView[]>([]);
    const [permissions, setPermissions] = useState<PermissionAuditStatus | null>(null);
    const [previewOrbState, setPreviewOrbState] = useState<AppStateKind>('idle');
    const [probing, setProbing] = useState(false);
    const [hasProbedEngines, setHasProbedEngines] = useState(false);
    const [keyInput, setKeyInput] = useState('');
    const [keyTargetId, setKeyTargetId] = useState<KeyProviderId>('openai');
    const [keyStatus, setKeyStatus] = useState<string | null>(null);
    const [permNotice, setPermNotice] = useState<string | null>(null);
    const [launching, setLaunching] = useState(false);
    const readyOrbRef = useRef<HTMLDivElement | null>(null);
    const isMac = isMacPlatform();

    useTheme(settings?.theme, false, settings?.accentColor);

    const loadData = useCallback(async () => {
        const [p, perm] = await Promise.all([aviApi.listProviders(), aviApi.checkOsPermissions()]);
        setProviders(p);
        setPermissions(perm);
    }, []);

    useEffect(() => {
        void loadData();
        const unlisteners = [
            subscribeTauriEvent('avi://providers-updated', () => {
                void aviApi.listProviders().then(setProviders);
            }),
            subscribeTauriEvent('avi://reset-completed', () => {
                setStep(0);
                setDirection(-1);
                setPreviewOrbState('idle');
                setHasProbedEngines(false);
                setKeyInput('');
                setKeyStatus(null);
                setPermNotice(null);
                setLaunching(false);
                void refreshSettings();
                void loadData();
            }),
        ];

        return () => {
            for (const fn of unlisteners) fn();
        };
    }, [loadData, refreshSettings]);

    const handleRefreshEngines = useCallback(async () => {
        setProbing(true);
        try {
            const cliIds = providers
                .filter((p) => p.config.category === 'local_cli_agent')
                .map((p) => p.config.id);
            await Promise.allSettled(
                cliIds.map(async (id) => {
                    await aviApi.probeProvider(id);
                    await aviApi.discoverProviderModels(id);
                })
            );
        } finally {
            setProviders(await aviApi.listProviders());
            setProbing(false);
            setHasProbedEngines(true);
        }
    }, [providers]);

    useEffect(() => {
        if (step === 2 && providers.length > 0 && !hasProbedEngines && !probing) {
            void handleRefreshEngines();
        }
    }, [step, providers.length, hasProbedEngines, probing, handleRefreshEngines]);

    const goTo = (next: number) => {
        setDirection(next > step ? 1 : -1);
        setStep(next);
        if (next === 4) {
            setPreviewOrbState('completed');
        } else if (next === 1) {
            setPreviewOrbState('thinking');
        } else {
            setPreviewOrbState('idle');
        }
    };

    const handlePatchSettings = async (patch: Partial<AppSettings>): Promise<void> => {
        await patchSettings(patch);
    };

    const handleFinishOnboarding = async () => {
        if (launching) return;
        setLaunching(true);
        let origin: { originX: number; originY: number } | undefined;
        try {
            const win = getCurrentWindow();
            const [pos, dpr] = await Promise.all([win.innerPosition(), win.scaleFactor()]);
            const rect = readyOrbRef.current?.getBoundingClientRect();
            const localX = rect ? rect.left + rect.width / 2 : window.innerWidth / 2;
            const localY = rect ? rect.top + rect.height / 2 : window.innerHeight / 2;
            origin = {
                originX: pos.x / dpr + localX,
                originY: pos.y / dpr + localY,
            };
        } catch {
            origin = undefined;
        }
        await new Promise<void>((resolve) => window.setTimeout(resolve, 140));
        playSound('launch', settings?.soundEffects ?? true);
        await aviApi.completeOnboarding(origin);
    };

    const handleSaveApiKey = async () => {
        const target = providers.find((p) => p.config.id === keyTargetId);
        if (!target || !keyInput.trim()) return;
        try {
            await aviApi.saveProvider(target.config, keyInput.trim());
            setKeyInput('');
            setKeyStatus(`Saved ${target.config.name} key to OS Keychain.`);
            setProviders(await aviApi.listProviders());
        } catch (err) {
            setKeyStatus(err instanceof Error ? err.message : 'Keychain access was declined.');
        }
    };

    const installedCliEngines = providers.filter(
        (p) => p.config.category === 'local_cli_agent' && p.status.level !== 'missing_binary'
    );

    if (!settings) {
        return <AviSplash state="thinking" status="Preparing setup assistant" />;
    }

    return (
        <div className="w-screen h-screen flex flex-col bg-transparent text-[var(--avi-text)] overflow-hidden">
            <header
                data-tauri-drag-region
                className={`h-8 pr-2.5 border-b border-[var(--avi-border)] bg-[var(--avi-toolbar-bg)] flex items-center justify-between gap-3 shrink-0 ${
                    isMac ? 'pl-[82px]' : 'pl-3'
                }`}
            >
                <div
                    data-tauri-drag-region
                    className="flex items-center gap-1.5 min-w-0 pointer-events-none"
                >
                    <AviOrb state={previewOrbState} size={15} accentColor={settings.accentColor} />
                    <span className="text-[13px] leading-none font-display font-bold tracking-tight">
                        avi.
                    </span>
                    <span className="text-[11px] leading-none text-[var(--avi-text-muted)] font-medium">
                        Setup
                    </span>
                </div>

                <div className="flex items-center gap-1.5">
                    {STEP_LABELS.map((label, idx) => (
                        <button
                            key={label}
                            type="button"
                            aria-label={label}
                            onClick={() => goTo(idx)}
                            className="flex items-center cursor-pointer group py-1"
                            title={label}
                        >
                            <span
                                className={`h-1.5 rounded-[1px] transition-all duration-300 ${
                                    idx === step
                                        ? 'w-5 bg-[var(--avi-accent)]'
                                        : idx < step
                                          ? 'w-2 bg-[var(--avi-accent)] opacity-55'
                                          : 'w-2 bg-[var(--avi-border-strong)] group-hover:bg-[var(--avi-text-muted)]'
                                }`}
                            />
                        </button>
                    ))}
                </div>

                <Button
                    variant="ghost"
                    size="xs"
                    disabled={launching}
                    onClick={() => void handleFinishOnboarding()}
                >
                    Skip
                </Button>
            </header>

            <main className="flex-1 min-h-0 flex items-center justify-center px-6 sm:px-10 py-6 relative overflow-y-auto avi-scroll bg-[var(--avi-content-bg)]">
                <AnimatePresence mode="wait" custom={direction}>
                    <motion.div
                        key={step}
                        custom={direction}
                        initial={{ opacity: 0, x: direction * 24 }}
                        animate={{ opacity: 1, x: 0 }}
                        exit={{ opacity: 0, x: direction * -24 }}
                        transition={{ type: 'spring', stiffness: 360, damping: 32 }}
                        className="w-full max-w-xl my-auto"
                    >
                        {step === 0 && (
                            <WelcomeStep
                                previewOrbState={previewOrbState}
                                accentColor={settings.accentColor}
                            />
                        )}
                        {step === 1 && (
                            <CompanionStep
                                settings={settings}
                                previewOrbState={previewOrbState}
                                permissions={permissions}
                                onPatch={handlePatchSettings}
                            />
                        )}
                        {step === 2 && (
                            <EngineStep
                                installedCliEngines={installedCliEngines}
                                probing={probing}
                                keyTargetId={keyTargetId}
                                keyInput={keyInput}
                                keyStatus={keyStatus}
                                onRefreshEngines={() => void handleRefreshEngines()}
                                onUpdateProviders={setProviders}
                                onChangeKeyTarget={setKeyTargetId}
                                onChangeKeyInput={setKeyInput}
                                onSaveApiKey={() => void handleSaveApiKey()}
                            />
                        )}
                        {step === 3 && (
                            <PermissionsStep
                                permissions={permissions}
                                permNotice={permNotice}
                                onRefreshPermissions={setPermissions}
                                onPermNotice={setPermNotice}
                            />
                        )}
                        {step === 4 && (
                            <ReadyStep
                                readyOrbRef={readyOrbRef}
                                launching={launching}
                                settings={settings}
                                permissions={permissions}
                            />
                        )}
                    </motion.div>
                </AnimatePresence>
            </main>

            <footer className="h-14 px-6 sm:px-8 border-t border-[var(--avi-border)] bg-[var(--avi-toolbar-bg)] flex items-center justify-between shrink-0">
                <Button
                    variant="ghost"
                    size="sm"
                    disabled={step === 0}
                    icon={<ArrowLeft className="w-3.5 h-3.5" />}
                    onClick={() => goTo(Math.max(0, step - 1))}
                >
                    Back
                </Button>

                <div className="font-pixel text-[10px] text-[var(--avi-text-muted)] tabular-nums">
                    Step {step + 1} of {STEP_LABELS.length}
                </div>

                {step < STEP_LABELS.length - 1 ? (
                    <Button variant="primary" size="sm" onClick={() => goTo(step + 1)}>
                        <span>Continue</span>
                        <ArrowRight className="w-3.5 h-3.5" />
                    </Button>
                ) : (
                    <Button
                        variant="primary"
                        size="sm"
                        disabled={launching}
                        icon={<Sparkles className="w-3.5 h-3.5" />}
                        onClick={() => void handleFinishOnboarding()}
                    >
                        Start using avi.
                    </Button>
                )}
            </footer>
        </div>
    );
};
