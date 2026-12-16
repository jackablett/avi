import { useState } from 'react';
import { Activity, Plus, RefreshCw, Trash2 } from 'lucide-react';
import { aviApi } from '@/api/client';
import type { ProviderConfig, ProviderKind, ProviderView } from '@/api/types';
import { ProviderBadge } from '@/ui/components/provider-badge';
import { AlertDialog } from '@/ui/controls/alert-dialog';
import { Button, IconButton } from '@/ui/controls/button';
import { Input } from '@/ui/controls/input';
import { SectionHeader, SurfaceCard } from '@/ui/controls/section-card';
import { SelectMenu } from '@/ui/controls/select-menu';
import { Switch } from '@/ui/controls/switch';

interface ProvidersSectionProps {
    providers: ProviderView[];
    accentColor?: string;
    onRefresh: () => Promise<void>;
    onNotice: (msg: string) => void;
}

const BUILTIN_IDS = new Set([
    'agy-cli',
    'codex-cli',
    'claude-code',
    'openai',
    'claude-api',
    'gemini',
    'ollama',
]);

const CLI_PLACEHOLDER: Partial<Record<ProviderKind, string>> = {
    agy_cli: 'Auto-detect agy from PATH',
    codex_cli: 'Auto-detect codex from PATH',
    claude_code: 'Auto-detect claude from PATH',
    custom_cli: 'Executable path (e.g. /usr/local/bin/my-agent)',
};

export const ProvidersSection = ({
    providers,
    accentColor,
    onRefresh,
    onNotice,
}: ProvidersSectionProps) => {
    const [secretInputs, setSecretInputs] = useState<Record<string, string>>({});
    const [pendingDeleteProvider, setPendingDeleteProvider] = useState<ProviderConfig | null>(null);
    const [deletingProvider, setDeletingProvider] = useState(false);
    const [busyId, setBusyId] = useState<string | null>(null);
    const [showAddForm, setShowAddForm] = useState(false);
    const [draftKind, setDraftKind] = useState<'open_ai_compatible' | 'custom_cli'>(
        'open_ai_compatible'
    );
    const [draftName, setDraftName] = useState('');
    const [draftLocation, setDraftLocation] = useState('');
    const [draftModel, setDraftModel] = useState('');
    const [draftKey, setDraftKey] = useState('');

    const isInstalledOrActive = (p: ProviderView) =>
        p.status.level === 'ready' ||
        p.status.level === 'auth_required' ||
        (p.config.enabled &&
            p.status.level !== 'missing_binary' &&
            p.status.level !== 'missing_api_key');

    const readyProviders = providers.filter(isInstalledOrActive);
    const otherProviders = providers.filter((p) => !isInstalledOrActive(p));

    const saveCfg = async (cfg: ProviderConfig, apiKey: string | null) => {
        setBusyId(cfg.id);
        try {
            await aviApi.saveProvider(cfg, apiKey);
            if (apiKey) setSecretInputs((prev) => ({ ...prev, [cfg.id]: '' }));
            await onRefresh();
            onNotice(`Saved ${cfg.name}`);
        } catch (err) {
            onNotice(err instanceof Error ? err.message : String(err));
        } finally {
            setBusyId(null);
        }
    };

    const discoverModels = async (id: string) => {
        setBusyId(id);
        try {
            const models = await aviApi.discoverProviderModels(id);
            await onRefresh();
            onNotice(`Discovered ${models.length} live models`);
        } catch (err) {
            onNotice(err instanceof Error ? err.message : String(err));
        } finally {
            setBusyId(null);
        }
    };

    const handleAddCustom = async () => {
        const cleanName = draftName.trim();
        const cleanLoc = draftLocation.trim();
        if (!cleanName || !cleanLoc) return;

        const now = new Date().toISOString();
        const slug = cleanName
            .toLowerCase()
            .replace(/[^a-z0-9]+/g, '-')
            .replace(/^-|-$/g, '');
        const id = `custom-${slug || 'provider'}-${Date.now().toString(36)}`;
        const isCli = draftKind === 'custom_cli';
        const cleanModel = draftModel.trim() || null;

        const cfg: ProviderConfig = {
            id,
            name: cleanName,
            kind: draftKind,
            category: isCli ? 'local_cli_agent' : 'api_provider',
            enabled: true,
            baseUrl: isCli ? null : cleanLoc,
            executablePath: isCli ? cleanLoc : null,
            defaultModel: cleanModel,
            models: cleanModel
                ? [
                      {
                          id: cleanModel,
                          name: cleanModel,
                          contextWindow: null,
                          supportsVision: false,
                          supportsTools: true,
                      },
                  ]
                : [],
            extraArgs: [],
            customHeaders: {},
            envVars: {},
            useAcp: false,
            sandbox: false,
            requiresApiKey: !isCli,
            createdAt: now,
            updatedAt: now,
        };

        await saveCfg(cfg, !isCli && draftKey.trim() ? draftKey.trim() : null);
        setDraftName('');
        setDraftLocation('');
        setDraftModel('');
        setDraftKey('');
        setShowAddForm(false);
    };

    const renderCard = (view: ProviderView) => {
        const cfg = view.config;
        const keyDraft = secretInputs[cfg.id] ?? '';
        const isBuiltin = BUILTIN_IDS.has(cfg.id);
        const modelOptions = [
            { value: '', label: 'Auto (Fast default)' },
            ...cfg.models.map((m) => ({ value: m.id, label: m.name })),
        ];

        const binaryName = view.status.resolvedPath
            ? view.status.resolvedPath.split(/[/\\]/).filter(Boolean).pop()
            : null;
        const metaParts: string[] = [];
        if (cfg.category === 'local_cli_agent' && binaryName && !binaryName.startsWith('http')) {
            metaParts.push(binaryName);
        }
        if (view.status.version) {
            metaParts.push(view.status.version);
        }
        if (cfg.models.length > 0) {
            metaParts.push(`${cfg.models.length} models`);
        }
        const metaSummary = metaParts.join(' · ');

        return (
            <SurfaceCard key={cfg.id} className="mb-0 flex flex-col gap-3">
                <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2 flex-wrap">
                            <span className="text-[13.5px] font-semibold text-[var(--avi-text)] truncate">
                                {cfg.name}
                            </span>
                            <ProviderBadge level={view.status.level} label={view.status.message} />
                        </div>
                        {metaSummary && (
                            <div
                                title={view.status.resolvedPath ?? undefined}
                                className="text-[11.5px] text-[var(--avi-text-muted)] mt-0.5 truncate"
                            >
                                {metaSummary}
                            </div>
                        )}
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                        {!isBuiltin && (
                            <IconButton
                                size="sm"
                                aria-label={`Delete ${cfg.name}`}
                                title="Remove custom provider"
                                onClick={() => setPendingDeleteProvider(cfg)}
                            >
                                <Trash2 className="w-3.5 h-3.5 text-[var(--avi-text-muted)] hover:text-[var(--avi-danger)]" />
                            </IconButton>
                        )}
                        <Switch
                            checked={cfg.enabled}
                            ariaLabel={`Enable ${cfg.name}`}
                            onChange={(enabled) => void saveCfg({ ...cfg, enabled }, null)}
                        />
                    </div>
                </div>

                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                    {cfg.category === 'local_cli_agent' ? (
                        <div>
                            <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                                Executable path (optional override)
                            </label>
                            <Input
                                placeholder={
                                    CLI_PLACEHOLDER[cfg.kind] ?? 'Auto-detect executable from PATH'
                                }
                                defaultValue={cfg.executablePath ?? ''}
                                onBlur={(e) => {
                                    const next = e.target.value.trim() || null;
                                    if (next !== cfg.executablePath) {
                                        void saveCfg({ ...cfg, executablePath: next }, null);
                                    }
                                }}
                            />
                        </div>
                    ) : (
                        <div>
                            <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                                Endpoint URL
                            </label>
                            <Input
                                defaultValue={cfg.baseUrl ?? ''}
                                onBlur={(e) => {
                                    const next = e.target.value.trim() || null;
                                    if (next !== cfg.baseUrl)
                                        void saveCfg({ ...cfg, baseUrl: next }, null);
                                }}
                            />
                        </div>
                    )}

                    {cfg.requiresApiKey ? (
                        <div>
                            <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                                API key {view.hasSecret ? '(saved in Keychain)' : ''}
                            </label>
                            <div className="flex gap-1.5">
                                <Input
                                    type="password"
                                    value={keyDraft}
                                    placeholder={view.hasSecret ? '••••••••••••' : 'Paste API key'}
                                    onChange={(e) =>
                                        setSecretInputs((prev) => ({
                                            ...prev,
                                            [cfg.id]: e.target.value,
                                        }))
                                    }
                                />
                                <Button
                                    variant="primary"
                                    size="sm"
                                    disabled={!keyDraft.trim()}
                                    onClick={() => void saveCfg(cfg, keyDraft)}
                                >
                                    Save
                                </Button>
                                {view.hasSecret && (
                                    <Button
                                        variant="secondary"
                                        size="sm"
                                        onClick={() =>
                                            void aviApi
                                                .clearProviderSecret(cfg.id)
                                                .then(onRefresh)
                                                .catch((err) =>
                                                    onNotice(
                                                        err instanceof Error
                                                            ? err.message
                                                            : String(err)
                                                    )
                                                )
                                        }
                                    >
                                        Clear
                                    </Button>
                                )}
                            </div>
                        </div>
                    ) : (
                        <div>
                            <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                                Default model ({cfg.models.length} discovered)
                            </label>
                            {cfg.models.length > 0 ? (
                                <SelectMenu
                                    value={cfg.defaultModel ?? ''}
                                    options={modelOptions}
                                    className="w-full"
                                    onChange={(val) =>
                                        void saveCfg({ ...cfg, defaultModel: val || null }, null)
                                    }
                                />
                            ) : (
                                <Input
                                    placeholder="Auto or enter model ID"
                                    defaultValue={cfg.defaultModel ?? ''}
                                    onBlur={(e) => {
                                        const next = e.target.value.trim() || null;
                                        if (next !== cfg.defaultModel) {
                                            void saveCfg({ ...cfg, defaultModel: next }, null);
                                        }
                                    }}
                                />
                            )}
                        </div>
                    )}
                </div>

                {cfg.requiresApiKey && (
                    <div>
                        <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                            Default model ({cfg.models.length} discovered)
                        </label>
                        {cfg.models.length > 0 ? (
                            <SelectMenu
                                value={cfg.defaultModel ?? ''}
                                options={modelOptions}
                                className="w-full"
                                onChange={(val) =>
                                    void saveCfg({ ...cfg, defaultModel: val || null }, null)
                                }
                            />
                        ) : (
                            <Input
                                placeholder="Save API key and fetch live models, or type model ID"
                                defaultValue={cfg.defaultModel ?? ''}
                                onBlur={(e) => {
                                    const next = e.target.value.trim() || null;
                                    if (next !== cfg.defaultModel) {
                                        void saveCfg({ ...cfg, defaultModel: next }, null);
                                    }
                                }}
                            />
                        )}
                    </div>
                )}

                {cfg.kind === 'agy_cli' && (
                    <div className="flex flex-wrap items-center gap-6 pt-0.5 text-xs text-[var(--avi-text-secondary)]">
                        <div className="inline-flex items-center gap-2">
                            <Switch
                                checked={cfg.useAcp}
                                ariaLabel="Use Agent Client Protocol"
                                onChange={(useAcp) => void saveCfg({ ...cfg, useAcp }, null)}
                            />
                            <span>Agent Client Protocol (agy acp)</span>
                        </div>
                        <div className="inline-flex items-center gap-2">
                            <Switch
                                checked={cfg.sandbox}
                                ariaLabel="Enable AGY sandbox"
                                onChange={(sandbox) => void saveCfg({ ...cfg, sandbox }, null)}
                            />
                            <span>Upstream CLI sandbox</span>
                        </div>
                    </div>
                )}

                <div className="flex items-center gap-2 pt-0.5">
                    <Button
                        size="sm"
                        icon={<Activity className="w-3.5 h-3.5" />}
                        onClick={async () => {
                            setBusyId(cfg.id);
                            try {
                                const res = await aviApi.probeProvider(cfg.id);
                                await onRefresh();
                                onNotice(`${cfg.name}: ${res.message}`);
                            } finally {
                                setBusyId(null);
                            }
                        }}
                    >
                        Test connection
                    </Button>
                    {view.capabilities.modelDiscovery && (
                        <Button
                            size="sm"
                            icon={
                                <RefreshCw
                                    className={`w-3.5 h-3.5 ${busyId === cfg.id ? 'animate-spin' : ''}`}
                                />
                            }
                            onClick={() => void discoverModels(cfg.id)}
                        >
                            Fetch live models
                        </Button>
                    )}
                </div>
            </SurfaceCard>
        );
    };

    return (
        <div className="flex flex-col gap-5">
            <div>
                <SectionHeader
                    title="Installed & active engines"
                    subtitle="Engines detected on this device or configured with credentials in OS Keychain."
                />

                {readyProviders.length > 0 ? (
                    <div className="flex flex-col gap-3">{readyProviders.map(renderCard)}</div>
                ) : (
                    <SurfaceCard className="mb-0 text-xs text-[var(--avi-text-secondary)]">
                        No ready engines detected yet. Enable a local CLI override or save an API
                        key below.
                    </SurfaceCard>
                )}
            </div>

            {otherProviders.length > 0 && (
                <details className="group">
                    <summary className="text-xs font-medium text-[var(--avi-text-secondary)] hover:text-[var(--avi-text)] cursor-pointer select-none py-1.5">
                        Other API keys & uninstalled CLIs ({otherProviders.length})
                    </summary>
                    <div className="flex flex-col gap-3 mt-2.5">
                        {otherProviders.map(renderCard)}
                    </div>
                </details>
            )}

            {!showAddForm ? (
                <div>
                    <Button
                        variant="secondary"
                        icon={<Plus className="w-3.5 h-3.5" />}
                        onClick={() => setShowAddForm(true)}
                    >
                        Add custom endpoint or CLI
                    </Button>
                </div>
            ) : (
                <SurfaceCard className="mb-0 flex flex-col gap-3">
                    <div className="flex items-center justify-between">
                        <span className="text-xs font-semibold">New custom AI provider</span>
                        <Button variant="ghost" size="sm" onClick={() => setShowAddForm(false)}>
                            Cancel
                        </Button>
                    </div>
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                        <SelectMenu
                            value={draftKind}
                            options={[
                                { value: 'open_ai_compatible', label: 'OpenAI-compatible API' },
                                { value: 'custom_cli', label: 'Custom CLI command' },
                            ]}
                            onChange={(val) => {
                                if (val === 'open_ai_compatible' || val === 'custom_cli') {
                                    setDraftKind(val);
                                }
                            }}
                        />
                        <Input
                            placeholder="Display name (e.g. Groq / OpenRouter)"
                            value={draftName}
                            onChange={(e) => setDraftName(e.target.value)}
                        />
                        <Input
                            placeholder={
                                draftKind === 'custom_cli'
                                    ? 'Executable path or binary name'
                                    : 'Base URL (https://.../v1)'
                            }
                            value={draftLocation}
                            onChange={(e) => setDraftLocation(e.target.value)}
                        />
                        <Input
                            placeholder="Default model ID (optional)"
                            value={draftModel}
                            onChange={(e) => setDraftModel(e.target.value)}
                        />
                    </div>
                    {draftKind === 'open_ai_compatible' && (
                        <Input
                            type="password"
                            placeholder="API key (stored in OS Keychain, optional)"
                            value={draftKey}
                            onChange={(e) => setDraftKey(e.target.value)}
                        />
                    )}
                    <div className="flex justify-end pt-0.5">
                        <Button
                            variant="secondary"
                            size="sm"
                            disabled={!draftName.trim() || !draftLocation.trim()}
                            onClick={() => void handleAddCustom()}
                        >
                            Save custom provider
                        </Button>
                    </div>
                </SurfaceCard>
            )}

            <AlertDialog
                open={Boolean(pendingDeleteProvider)}
                danger
                busy={deletingProvider}
                accentColor={accentColor}
                title="Remove custom provider?"
                description={`Remove "${pendingDeleteProvider?.name || ''}" and any stored credential for this provider?`}
                confirmLabel={deletingProvider ? 'Removing...' : 'Remove provider'}
                onCancel={() => {
                    if (!deletingProvider) setPendingDeleteProvider(null);
                }}
                onConfirm={() => {
                    if (!pendingDeleteProvider) return;
                    const targetId = pendingDeleteProvider.id;
                    setDeletingProvider(true);
                    void aviApi
                        .deleteProvider(targetId)
                        .then(async () => {
                            await onRefresh();
                            setPendingDeleteProvider(null);
                        })
                        .catch((err) => onNotice(err instanceof Error ? err.message : String(err)))
                        .finally(() => setDeletingProvider(false));
                }}
            />
        </div>
    );
};
