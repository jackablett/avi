import { useState } from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { aviApi } from '@/api/client';
import type { McpServerConfig, McpTransport } from '@/api/types';
import { AlertDialog } from '@/ui/controls/alert-dialog';
import { Button, IconButton } from '@/ui/controls/button';
import { Input } from '@/ui/controls/input';
import { SectionHeader, SurfaceCard } from '@/ui/controls/section-card';
import { SelectMenu } from '@/ui/controls/select-menu';

const TRANSPORT_OPTIONS = [
    { value: 'stdio', label: 'Stdio subprocess' },
    { value: 'http', label: 'Streamable HTTP' },
];

export const IntegrationsSection = ({
    mcpServers,
    accentColor,
    onRefreshMcp,
    onNotice,
}: {
    mcpServers: McpServerConfig[];
    accentColor?: string;
    onRefreshMcp: () => Promise<void>;
    onNotice: (msg: string) => void;
}) => {
    const [name, setName] = useState('');
    const [transport, setTransport] = useState<McpTransport>('stdio');
    const [command, setCommand] = useState('');
    const [args, setArgs] = useState('');
    const [url, setUrl] = useState('');
    const [pendingDeleteServer, setPendingDeleteServer] = useState<McpServerConfig | null>(null);
    const [deletingServer, setDeletingServer] = useState(false);

    const addMcp = async () => {
        if (!name.trim()) return;
        const server: McpServerConfig = {
            id: '',
            name: name.trim(),
            transport,
            command: transport === 'stdio' ? command.trim() || null : null,
            args:
                transport === 'stdio'
                    ? args
                          .split(' ')
                          .map((s) => s.trim())
                          .filter(Boolean)
                    : [],
            url: transport === 'http' ? url.trim() || null : null,
            envVars: {},
            enabled: true,
            tools: [],
            updatedAt: new Date().toISOString(),
        };
        try {
            await aviApi.saveMcpServer(server);
            setName('');
            setCommand('');
            setArgs('');
            setUrl('');
            await onRefreshMcp();
            onNotice(`Saved MCP server ${server.name}`);
        } catch (err) {
            onNotice(err instanceof Error ? err.message : String(err));
        }
    };

    return (
        <>
            <SectionHeader
                title="External MCP servers"
                subtitle="Verified external tool servers forwarded into local CLI agent sessions. Shell wrappers and LAN servers are blocked automatically."
            />

            {mcpServers.length > 0 && (
                <div className="flex flex-col gap-2.5 mb-4">
                    {mcpServers.map((s) => (
                        <SurfaceCard
                            key={s.id}
                            className="mb-0 p-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
                        >
                            <div className="min-w-0">
                                <div className="text-[13px] font-medium">
                                    {s.name}{' '}
                                    <span className="text-[11px] text-[var(--avi-text-muted)]">
                                        ({s.transport})
                                    </span>
                                </div>
                                <div className="text-xs text-[var(--avi-text-secondary)] truncate">
                                    {s.transport === 'http'
                                        ? s.url
                                        : `${s.command ?? ''} ${s.args.join(' ')}`}
                                    {s.tools.length > 0 ? ` - ${s.tools.length} tools` : ''}
                                </div>
                            </div>
                            <div className="flex items-center gap-1.5 shrink-0">
                                <Button
                                    size="sm"
                                    onClick={async () => {
                                        try {
                                            const tools = await aviApi.testMcpServer(s.id);
                                            await onRefreshMcp();
                                            onNotice(`${s.name}: ${tools.length} tools discovered`);
                                        } catch (err) {
                                            onNotice(
                                                err instanceof Error ? err.message : String(err)
                                            );
                                        }
                                    }}
                                >
                                    Discover tools
                                </Button>
                                <IconButton
                                    size="md"
                                    aria-label={`Remove ${s.name}`}
                                    title="Remove MCP server"
                                    onClick={() => setPendingDeleteServer(s)}
                                >
                                    <Trash2 className="w-3.5 h-3.5 text-[var(--avi-text-muted)] hover:text-[var(--avi-danger)]" />
                                </IconButton>
                            </div>
                        </SurfaceCard>
                    ))}
                </div>
            )}

            <SurfaceCard className="mb-0 flex flex-col gap-3">
                <div className="text-xs font-semibold text-[var(--avi-text)]">Add MCP server</div>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                    <div>
                        <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                            Name
                        </label>
                        <Input
                            value={name}
                            onChange={(e) => setName(e.target.value)}
                            placeholder="e.g. filesystem"
                        />
                    </div>
                    <div>
                        <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                            Transport
                        </label>
                        <SelectMenu
                            value={transport}
                            options={TRANSPORT_OPTIONS}
                            className="w-full"
                            onChange={(val) => setTransport(val as McpTransport)}
                        />
                    </div>
                    {transport === 'stdio' ? (
                        <>
                            <div>
                                <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                                    Command
                                </label>
                                <Input
                                    value={command}
                                    onChange={(e) => setCommand(e.target.value)}
                                    placeholder="e.g. npx, uvx"
                                />
                            </div>
                            <div>
                                <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                                    Arguments
                                </label>
                                <Input
                                    value={args}
                                    onChange={(e) => setArgs(e.target.value)}
                                    placeholder="e.g. -y @mcp/server"
                                />
                            </div>
                        </>
                    ) : (
                        <div className="sm:col-span-2">
                            <label className="block text-[11px] text-[var(--avi-text-muted)] mb-1">
                                Endpoint URL
                            </label>
                            <Input
                                value={url}
                                onChange={(e) => setUrl(e.target.value)}
                                placeholder="https://example.com/mcp"
                            />
                        </div>
                    )}
                </div>
                <div className="flex justify-end pt-0.5">
                    <Button
                        variant="secondary"
                        size="sm"
                        disabled={
                            !name.trim() || (transport === 'stdio' ? !command.trim() : !url.trim())
                        }
                        icon={<Plus className="w-3.5 h-3.5" />}
                        onClick={() => void addMcp()}
                    >
                        Add MCP server
                    </Button>
                </div>
            </SurfaceCard>

            <AlertDialog
                open={Boolean(pendingDeleteServer)}
                danger
                busy={deletingServer}
                accentColor={accentColor}
                title="Remove MCP server?"
                description={`Remove "${pendingDeleteServer?.name || ''}" from configured integrations?`}
                confirmLabel={deletingServer ? 'Removing...' : 'Remove server'}
                onCancel={() => {
                    if (!deletingServer) setPendingDeleteServer(null);
                }}
                onConfirm={() => {
                    if (!pendingDeleteServer) return;
                    const targetId = pendingDeleteServer.id;
                    setDeletingServer(true);
                    void aviApi
                        .deleteMcpServer(targetId)
                        .then(async () => {
                            await onRefreshMcp();
                            setPendingDeleteServer(null);
                        })
                        .catch((err) => onNotice(err instanceof Error ? err.message : String(err)))
                        .finally(() => setDeletingServer(false));
                }}
            />
        </>
    );
};
