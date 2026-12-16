import { useEffect, useState } from 'react';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { Download, FolderOpen, RefreshCw, Sparkles } from 'lucide-react';
import { aviApi } from '@/api/client';
import type { AppSettings, AppUpdateInfo, ThemeMode } from '@/api/types';
import { AviOrb } from '@/ui/components/avi-orb';
import { AccentPicker } from '@/ui/controls/accent-picker';
import { Badge } from '@/ui/controls/badge';
import { Button } from '@/ui/controls/button';
import { Input } from '@/ui/controls/input';
import { SectionHeader, SettingRow, SurfaceGroup, ToggleRow } from '@/ui/controls/section-card';
import { SelectMenu } from '@/ui/controls/select-menu';

const isThemeMode = (val: string): val is ThemeMode =>
    val === 'system' || val === 'light' || val === 'dark';

interface GeneralSectionProps {
    settings: AppSettings;
    updateInfo: AppUpdateInfo | null;
    checkingUpdates: boolean;
    onPatch: (patch: Partial<AppSettings>) => Promise<void>;
    onUpdateInfo: (info: AppUpdateInfo) => void;
    onCheckingUpdates: (checking: boolean) => void;
    onPromptUpdate: (info: AppUpdateInfo) => void;
    onRequestReset: () => void;
    onNotice: (message: string) => void;
}

export const GeneralSection = ({
    settings,
    updateInfo,
    checkingUpdates,
    onPatch,
    onUpdateInfo,
    onCheckingUpdates,
    onPromptUpdate,
    onRequestReset,
    onNotice,
}: GeneralSectionProps) => {
    const [repoInput, setRepoInput] = useState(settings.updates.repository ?? '');

    useEffect(() => {
        setRepoInput(settings.updates.repository ?? '');
    }, [settings.updates.repository]);

    return (
        <>
            <SectionHeader
                title="General & appearance"
                subtitle="System theme matching, Avi color, workspace defaults, and OS behavior."
            />
            <SurfaceGroup>
                <SettingRow
                    title="System appearance"
                    description="Follow macOS or Windows light and dark mode automatically."
                    control={
                        <SelectMenu
                            value={settings.theme}
                            options={[
                                { value: 'system', label: 'System (Automatic)' },
                                { value: 'light', label: 'Light' },
                                { value: 'dark', label: 'Dark' },
                            ]}
                            onChange={(val) => {
                                if (isThemeMode(val)) {
                                    void onPatch({ theme: val });
                                }
                            }}
                        />
                    }
                />
                <SettingRow
                    title="Avi color"
                    description="Customize Avi's orb glow, cursor trail, Generative UI cards, and screen accents."
                    control={
                        <div className="flex items-center gap-3">
                            <AviOrb state="idle" size={22} accentColor={settings.accentColor} />
                            <AccentPicker
                                compact
                                value={settings.accentColor}
                                onChange={(accentColor) => void onPatch({ accentColor })}
                            />
                        </div>
                    }
                />
                <SettingRow
                    title="Default workspace"
                    description={settings.activeProjectDir || 'Uses home directory unless chosen'}
                    control={
                        <Button
                            size="sm"
                            icon={<FolderOpen className="w-3.5 h-3.5" />}
                            onClick={async () => {
                                const dir = await openDialog({ directory: true, multiple: false });
                                if (typeof dir === 'string') {
                                    await onPatch({ activeProjectDir: dir });
                                }
                            }}
                        >
                            Choose folder
                        </Button>
                    }
                />
                <ToggleRow
                    title="Show Dock icon"
                    description="Keep Avi in the Dock in addition to the menu bar tray."
                    checked={settings.showDockIcon}
                    onChange={(showDockIcon) => void onPatch({ showDockIcon })}
                />
                <ToggleRow
                    title="Launch at login"
                    description="Start Avi automatically when you sign in."
                    checked={settings.launchAtLogin}
                    onChange={(launchAtLogin) => void onPatch({ launchAtLogin })}
                />
                <ToggleRow
                    title="UI sound effects"
                    description="Play subtle chimes on completion, approval prompts, and launch."
                    checked={settings.soundEffects}
                    onChange={(soundEffects) => void onPatch({ soundEffects })}
                />
                <SettingRow
                    title="Setup assistant"
                    description="Replay onboarding anytime."
                    control={
                        <Button
                            size="sm"
                            icon={<Sparkles className="w-3.5 h-3.5 text-[var(--avi-accent)]" />}
                            onClick={() => void aviApi.openOnboardingWindow()}
                        >
                            Replay setup
                        </Button>
                    }
                />
            </SurfaceGroup>

            <SurfaceGroup>
                <SettingRow
                    title="Version & updates"
                    description={
                        updateInfo?.message ??
                        (updateInfo
                            ? `${updateInfo.platform} (${updateInfo.arch})`
                            : 'Checking installed release metadata.')
                    }
                    control={
                        <div className="flex items-center gap-2 flex-wrap justify-end">
                            {updateInfo && (
                                <Badge
                                    variant="pixel"
                                    dot={updateInfo.updateAvailable ? 'success' : undefined}
                                    className="px-2 py-0.5"
                                >
                                    v{updateInfo.currentVersion}
                                </Badge>
                            )}
                            {updateInfo?.updateAvailable && updateInfo.latestVersion && (
                                <Button
                                    variant="primary"
                                    size="sm"
                                    icon={<Download className="w-3.5 h-3.5" />}
                                    onClick={() => onPromptUpdate(updateInfo)}
                                >
                                    Update to v{updateInfo.latestVersion}
                                </Button>
                            )}
                            <Button
                                size="sm"
                                disabled={checkingUpdates}
                                icon={
                                    <RefreshCw
                                        className={`w-3.5 h-3.5 ${checkingUpdates ? 'animate-spin' : ''}`}
                                    />
                                }
                                onClick={() => {
                                    onCheckingUpdates(true);
                                    void aviApi
                                        .checkAppUpdates(false)
                                        .then((info) => {
                                            onUpdateInfo(info);
                                            if (info.updateAvailable) {
                                                onPromptUpdate(info);
                                            } else if (info.message) {
                                                onNotice(info.message);
                                            }
                                        })
                                        .catch((err) => {
                                            onNotice(
                                                err instanceof Error ? err.message : String(err)
                                            );
                                        })
                                        .finally(() => {
                                            onCheckingUpdates(false);
                                        });
                                }}
                            >
                                {checkingUpdates ? 'Checking...' : 'Check now'}
                            </Button>
                        </div>
                    }
                />
                <ToggleRow
                    title="Automatic update checks"
                    description="Check GitHub Releases on launch and prompt when a newer version is published."
                    checked={settings.updates.autoCheck}
                    onChange={(autoCheck) =>
                        void onPatch({
                            updates: { ...settings.updates, autoCheck },
                        })
                    }
                />
                <SettingRow
                    title="Release repository"
                    description="GitHub owner/repo used for updates (auto-detected from build metadata or git origin when blank)."
                    control={
                        <div className="flex items-center gap-1.5">
                            <Input
                                value={repoInput}
                                onChange={(ev) => setRepoInput(ev.target.value)}
                                onKeyDown={(ev) => {
                                    if (ev.key === 'Enter') {
                                        ev.currentTarget.blur();
                                    }
                                }}
                                onBlur={() => {
                                    const nextRepo = repoInput.trim() || null;
                                    if (nextRepo !== settings.updates.repository) {
                                        void onPatch({
                                            updates: {
                                                ...settings.updates,
                                                repository: nextRepo,
                                            },
                                        });
                                    }
                                }}
                                placeholder={updateInfo?.repository ?? 'owner/repo'}
                                className="w-44 h-8 text-xs font-mono"
                            />
                        </div>
                    }
                />
            </SurfaceGroup>

            <SurfaceGroup>
                <SettingRow
                    title="Reset avi."
                    description="Clear all conversations, settings, MCP servers, and Keychain credentials, then restart into onboarding."
                    control={
                        <Button variant="danger" size="sm" onClick={onRequestReset}>
                            Reset &amp; log out
                        </Button>
                    }
                />
            </SurfaceGroup>
        </>
    );
};
