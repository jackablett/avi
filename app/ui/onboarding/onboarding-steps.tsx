import type { RefObject } from 'react';
import { motion } from 'motion/react';
import { KeyRound, Mic, MousePointer, PenTool, RefreshCw, Sparkles, Terminal } from 'lucide-react';
import { aviApi } from '@/api/client';
import type { AppSettings, AppStateKind, PermissionAuditStatus, ProviderView } from '@/api/types';
import { AviOrb } from '@/ui/components/avi-orb';
import { PermissionList } from '@/ui/components/permission-list';
import { ProviderBadge } from '@/ui/components/provider-badge';
import { AccentPicker } from '@/ui/controls/accent-picker';
import { Badge, StatusDot } from '@/ui/controls/badge';
import { Button } from '@/ui/controls/button';
import { Input } from '@/ui/controls/input';
import { SurfaceCard } from '@/ui/controls/section-card';
import { SelectMenu } from '@/ui/controls/select-menu';
import { ShortcutKeycaps } from '@/ui/controls/shortcut-keycaps';
import { Switch } from '@/ui/controls/switch';
import { Heading, Text } from '@/ui/controls/typography';

export type KeyProviderId = 'openai' | 'claude-api' | 'gemini';

const KEY_PROVIDER_OPTIONS: { value: KeyProviderId; label: string }[] = [
    { value: 'openai', label: 'OpenAI' },
    { value: 'claude-api', label: 'Anthropic Claude' },
    { value: 'gemini', label: 'Google Gemini' },
];

const isKeyProviderId = (val: string): val is KeyProviderId =>
    val === 'openai' || val === 'claude-api' || val === 'gemini';

export const WelcomeStep = ({
    previewOrbState,
    accentColor,
}: {
    previewOrbState: AppStateKind;
    accentColor: string;
}) => (
    <div className="flex flex-col items-center text-center gap-5 relative">
        <motion.div
            initial={{ scale: 0.88, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            transition={{ type: 'spring', stiffness: 280, damping: 24 }}
        >
            <AviOrb state={previewOrbState} size={78} accentColor={accentColor} interactive />
        </motion.div>

        <div className="space-y-2 relative">
            <h1 className="text-4xl font-display font-bold tracking-tight">avi.</h1>
            <p className="text-sm text-[var(--avi-text-secondary)] max-w-md leading-relaxed">
                Always within reach. A native desktop companion by Jack Ablett that follows your
                cursor, speaks naturally, draws crisp UI on screen, and runs local CLI and API
                agents.
            </p>
        </div>

        <div className="flex flex-wrap items-center justify-center gap-2 pt-1">
            {['Cursor companion', 'Speech mode', 'AGY · Codex · Claude'].map((pill) => (
                <Badge key={pill} variant="pixel" className="px-2.5 py-1">
                    {pill}
                </Badge>
            ))}
        </div>
    </div>
);

export const CompanionStep = ({
    settings,
    previewOrbState,
    permissions,
    onPatch,
}: {
    settings: AppSettings;
    previewOrbState: AppStateKind;
    permissions: PermissionAuditStatus | null;
    onPatch: (patch: Partial<AppSettings>) => Promise<void>;
}) => (
    <div className="flex flex-col gap-5">
        <div className="flex items-center justify-between">
            <div>
                <h2 className="text-xl font-semibold tracking-tight">Your cursor companion</h2>
                <p className="text-xs text-[var(--avi-text-secondary)] mt-1">
                    Avi stays subtle beside your pointer and glides across apps when working.
                </p>
            </div>
            <AviOrb state={previewOrbState} size={42} accentColor={settings.accentColor} />
        </div>

        <SurfaceCard className="mb-0 flex flex-col gap-3">
            <div className="flex items-center justify-between">
                <div className="flex items-center gap-2.5">
                    <MousePointer className="w-4 h-4 text-[var(--avi-accent)]" />
                    <div>
                        <div className="text-[13px] font-medium">Cursor-following orb</div>
                        <div className="text-xs text-[var(--avi-text-secondary)]">
                            Click-through and non-intrusive across monitors and spaces.
                        </div>
                    </div>
                </div>
                <Switch
                    checked={settings.cursorCompanion.enabled}
                    ariaLabel="Enable cursor-following orb"
                    onChange={(enabled) =>
                        void onPatch({
                            cursorCompanion: { ...settings.cursorCompanion, enabled },
                        })
                    }
                />
            </div>

            <div className="h-px bg-[var(--avi-border)]" />

            <div className="flex items-center justify-between gap-4">
                <div>
                    <div className="text-[13px] font-medium">Avi color</div>
                    <div className="text-xs text-[var(--avi-text-secondary)]">
                        Choose a signature glow color for Avi and screen drawings.
                    </div>
                </div>
                <AccentPicker
                    compact
                    value={settings.accentColor}
                    onChange={(accentColor) => void onPatch({ accentColor })}
                />
            </div>

            <div className="h-px bg-[var(--avi-border)]" />

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 pt-1">
                {[
                    {
                        shortcut: settings.shortcuts.toggleCommand,
                        desc: 'Open or dismiss command bar',
                        icon: <Sparkles className="w-3.5 h-3.5 text-[var(--avi-accent)]" />,
                    },
                    {
                        shortcut: settings.shortcuts.toggleAnnotate,
                        desc: 'Draw and annotate on screen',
                        icon: <PenTool className="w-3.5 h-3.5 text-[var(--avi-accent)]" />,
                    },
                    {
                        shortcut: settings.shortcuts.toggleSpeech,
                        desc: 'Hands-free Speech Mode (no GUI needed)',
                        icon: <Mic className="w-3.5 h-3.5 text-[var(--avi-accent)]" />,
                    },
                    {
                        shortcut: settings.shortcuts.toggleOrb,
                        desc: 'Show or hide cursor buddy',
                        icon: <MousePointer className="w-3.5 h-3.5 text-[var(--avi-accent)]" />,
                    },
                ].map((item) => (
                    <div
                        key={item.shortcut}
                        className="rounded-[8px] bg-[var(--avi-surface-solid)] border border-[var(--avi-border)] p-3 flex flex-col gap-1.5"
                    >
                        <div className="flex items-center gap-2 text-xs text-[var(--avi-text)]">
                            {item.icon}
                            <ShortcutKeycaps
                                shortcut={item.shortcut}
                                platform={permissions?.platform}
                            />
                        </div>
                        <div className="text-[11px] text-[var(--avi-text-secondary)]">
                            {item.desc}
                        </div>
                    </div>
                ))}
            </div>
        </SurfaceCard>
    </div>
);

export const EngineStep = ({
    installedCliEngines,
    probing,
    keyTargetId,
    keyInput,
    keyStatus,
    onRefreshEngines,
    onUpdateProviders,
    onChangeKeyTarget,
    onChangeKeyInput,
    onSaveApiKey,
}: {
    installedCliEngines: ProviderView[];
    probing: boolean;
    keyTargetId: KeyProviderId;
    keyInput: string;
    keyStatus: string | null;
    onRefreshEngines: () => void;
    onUpdateProviders: (providers: ProviderView[]) => void;
    onChangeKeyTarget: (id: KeyProviderId) => void;
    onChangeKeyInput: (val: string) => void;
    onSaveApiKey: () => void;
}) => (
    <div className="flex flex-col gap-4">
        <div className="flex items-start justify-between gap-3">
            <div>
                <h2 className="text-xl font-semibold tracking-tight">Connect your AI engines</h2>
                <p className="text-xs text-[var(--avi-text-secondary)] mt-1">
                    Avi connects directly to Google Antigravity CLI, OpenAI Codex CLI, Claude Code,
                    and API providers.
                </p>
            </div>
            <Button
                size="sm"
                icon={<RefreshCw className={`w-3.5 h-3.5 ${probing ? 'animate-spin' : ''}`} />}
                onClick={onRefreshEngines}
            >
                Probe all
            </Button>
        </div>

        {installedCliEngines.length > 0 ? (
            <SurfaceCard className="mb-0 flex flex-col divide-y divide-[var(--avi-border)] p-0 overflow-hidden">
                {installedCliEngines.map((cli) => (
                    <div
                        key={cli.config.id}
                        className="px-4 py-3 flex items-center justify-between gap-3"
                    >
                        <div className="flex items-start gap-3 min-w-0">
                            <Terminal className="w-4 h-4 text-[var(--avi-accent)] mt-0.5 shrink-0" />
                            <div className="min-w-0">
                                <div className="flex items-center gap-2 flex-wrap">
                                    <span className="text-[13px] font-semibold">
                                        {cli.config.name}
                                    </span>
                                    <ProviderBadge
                                        level={cli.status.level}
                                        label={cli.status.message}
                                    />
                                </div>
                                <div className="text-[11px] text-[var(--avi-text-secondary)] mt-0.5 truncate">
                                    {probing
                                        ? 'Detecting local engine and discovering models...'
                                        : `${cli.status.version ? `${cli.status.version} · ` : ''}${cli.config.models.length} models`}
                                </div>
                            </div>
                        </div>
                        <Switch
                            checked={cli.config.enabled}
                            ariaLabel={`Enable ${cli.config.name}`}
                            onChange={(enabled) =>
                                void aviApi
                                    .saveProvider({ ...cli.config, enabled }, null)
                                    .then(() => aviApi.listProviders().then(onUpdateProviders))
                            }
                        />
                    </div>
                ))}
            </SurfaceCard>
        ) : (
            <SurfaceCard className="mb-0 text-xs text-[var(--avi-text-secondary)]">
                No local CLI agents detected on PATH yet. Paste an API key below or configure custom
                binary paths later in Settings.
            </SurfaceCard>
        )}

        <SurfaceCard className="mb-0 flex flex-col gap-2.5">
            <div className="flex items-center gap-2 text-xs font-medium">
                <KeyRound className="w-3.5 h-3.5 text-[var(--avi-accent)]" />
                <span>Optional API key (stored in native OS Keychain)</span>
            </div>
            <div className="flex items-center gap-2 flex-wrap sm:flex-nowrap">
                <SelectMenu
                    value={keyTargetId}
                    options={KEY_PROVIDER_OPTIONS}
                    className="w-44 shrink-0"
                    onChange={(val) => {
                        if (isKeyProviderId(val)) {
                            onChangeKeyTarget(val);
                        }
                    }}
                />
                <Input
                    type="password"
                    value={keyInput}
                    onChange={(e) => onChangeKeyInput(e.target.value)}
                    placeholder="Paste API key (optional)"
                />
                <Button
                    variant="primary"
                    size="sm"
                    disabled={!keyInput.trim()}
                    onClick={onSaveApiKey}
                >
                    Save
                </Button>
            </div>
            {keyStatus && (
                <Text as="div" variant="muted" className="inline-flex items-center gap-1.5">
                    <StatusDot tone="success" />
                    <span>{keyStatus}</span>
                </Text>
            )}
        </SurfaceCard>
    </div>
);

export const PermissionsStep = ({
    permissions,
    permNotice,
    onRefreshPermissions,
    onPermNotice,
}: {
    permissions: PermissionAuditStatus | null;
    permNotice: string | null;
    onRefreshPermissions: (perm: PermissionAuditStatus) => void;
    onPermNotice: (msg: string | null) => void;
}) => (
    <div className="flex flex-col gap-4">
        <div>
            <h2 className="text-xl font-semibold tracking-tight">Privacy and permissions</h2>
            <p className="text-xs text-[var(--avi-text-secondary)] mt-1">
                Avi never captures your screen or clipboard silently. Grant access only for features
                you choose to use.
            </p>
        </div>

        {permissions && (
            <PermissionList
                permissions={permissions}
                onRefresh={onRefreshPermissions}
                onNotice={onPermNotice}
            />
        )}

        {permNotice && (
            <div className="rounded-[10px] px-3.5 py-2.5 text-xs bg-[var(--avi-surface-elevated)] border border-[var(--avi-border)] text-[var(--avi-text-secondary)]">
                {permNotice}
            </div>
        )}
    </div>
);

export const ReadyStep = ({
    readyOrbRef,
    launching,
    settings,
    permissions,
}: {
    readyOrbRef: RefObject<HTMLDivElement | null>;
    launching: boolean;
    settings: AppSettings;
    permissions: PermissionAuditStatus | null;
}) => (
    <div className="flex flex-col items-center text-center gap-5">
        <motion.div
            ref={readyOrbRef}
            initial={{ scale: 0.9, opacity: 0 }}
            animate={launching ? { scale: 0.35, opacity: 0 } : { scale: 1, opacity: 1 }}
            transition={
                launching
                    ? { duration: 0.14, ease: [0.32, 0, 0.67, 0] }
                    : { type: 'spring', stiffness: 320, damping: 24 }
            }
        >
            <AviOrb state="completed" size={64} accentColor={settings.accentColor} />
        </motion.div>
        <div className="space-y-2">
            <Badge variant="surface" dot="success" className="px-2.5 py-1 text-xs">
                Ready
            </Badge>
            <Heading level={2} className="text-2xl">
                <span className="font-display font-bold">avi.</span> is ready beside your cursor.
            </Heading>
            <p className="text-xs text-[var(--avi-text-secondary)] max-w-md leading-relaxed">
                Press{' '}
                <ShortcutKeycaps
                    shortcut={settings.shortcuts.toggleCommand}
                    platform={permissions?.platform}
                    className="mx-0.5 align-middle"
                />{' '}
                to open the command window, or press{' '}
                <ShortcutKeycaps
                    shortcut={settings.shortcuts.toggleSpeech}
                    platform={permissions?.platform}
                    className="mx-0.5 align-middle"
                />{' '}
                to talk hands-free anytime.
            </p>
        </div>
    </div>
);
