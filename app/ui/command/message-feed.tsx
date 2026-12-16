import { memo, useEffect, useRef, useState } from 'react';
import { Check, ChevronRight, Copy, RotateCcw, ShieldAlert, Volume2, VolumeX } from 'lucide-react';
import { aviApi } from '@/api/client';
import type { ChatMessage, PermissionPrompt, ToolActivity, TurnUsage } from '@/api/types';
import { AviOrb } from '@/ui/components/avi-orb';
import { MarkdownMessage } from '@/ui/components/markdown-message';
import { Button } from '@/ui/controls/button';

interface MessageFeedProps {
    messages: ChatMessage[];
    activeTaskId: string | null;
    streamText: string;
    streamThinking: string;
    streamTools: ToolActivity[];
    streamUsage: TurnUsage | null;
    pendingPermission: PermissionPrompt | null;
    accentColor?: string;
    onResolvePermission: (requestId: string, optionId: string) => void;
    onRetryLast: () => void;
}

const formatToolTitle = (rawTitle: string): string => {
    const trimmed = rawTitle.trim();
    const mcpMatch = /^(?:MCP Tool\s+)?(avi_[a-z0-9_]+)$/i.exec(trimmed);
    if (mcpMatch?.[1]) {
        return mcpMatch[1].toLowerCase().replace(/^avi_/, '').replace(/_/g, ' ');
    }
    if (trimmed.includes('avi-desktop-mcp')) {
        return 'avi-desktop';
    }
    if (/^File\s+/i.test(trimmed)) {
        const pathPart = trimmed.replace(/^File\s+/i, '').trim();
        return pathPart.split(/[/\\]/).pop() || pathPart;
    }
    return trimmed
        .split(/\s+/)
        .map((part) => {
            if (part.includes('/') || part.includes('\\')) {
                return part.split(/[/\\]/).filter(Boolean).pop() || part;
            }
            return part;
        })
        .join(' ');
};

const humanizeStatus = (status: string): string => {
    const lower = status.toLowerCase();
    if (lower === 'completed' || lower === 'done' || lower === 'ok') return 'done';
    if (lower === 'running' || lower === 'in_progress' || lower === 'working') return 'running';
    if (lower === 'failed' || lower === 'error') return 'failed';
    if (lower === 'blocked' || lower === 'denied') return 'blocked';
    return lower;
};

const toolLedColor = (status: string): string => {
    const lower = status.toLowerCase();
    if (lower === 'completed' || lower === 'done' || lower === 'ok') {
        return 'var(--avi-success)';
    }
    if (lower === 'failed' || lower === 'error' || lower === 'blocked' || lower === 'denied') {
        return 'var(--avi-danger)';
    }
    return 'var(--avi-accent)';
};

const ToolActivityGroup = memo(
    ({ tools, live = false }: { tools: ToolActivity[]; live?: boolean }) => {
        const [expanded, setExpanded] = useState(false);
        const [openOutputId, setOpenOutputId] = useState<string | null>(null);

        if (tools.length === 0) return null;

        const activeTool = [...tools].reverse().find((t) => {
            const s = t.status.toLowerCase();
            return s === 'running' || s === 'pending' || s === 'in_progress';
        });

        const latest = tools[tools.length - 1];
        const headline = activeTool
            ? `${formatToolTitle(activeTool.title)}...`
            : tools.length === 1 && latest
              ? formatToolTitle(latest.title)
              : `Used ${tools.length} tools`;

        const allDone =
            !activeTool &&
            tools.every((t) => {
                const s = t.status.toLowerCase();
                return s === 'completed' || s === 'done' || s === 'ok';
            });

        return (
            <div className="rounded-[9px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] overflow-hidden max-w-[68ch]">
                <button
                    type="button"
                    onClick={() => setExpanded((e) => !e)}
                    className="w-full px-3 py-1.5 flex items-center justify-between gap-2 text-left hover:bg-[var(--avi-surface-hover)] transition-colors cursor-pointer"
                >
                    <span className="inline-flex items-center gap-2 min-w-0">
                        <span
                            className={`w-1.5 h-1.5 rounded-[1px] shrink-0 ${
                                live && activeTool ? 'animate-pulse' : ''
                            }`}
                            style={{
                                backgroundColor: activeTool
                                    ? 'var(--avi-accent)'
                                    : allDone
                                      ? 'var(--avi-success)'
                                      : 'var(--avi-text-muted)',
                            }}
                        />
                        <span className="text-[12px] font-medium text-[var(--avi-text-secondary)] truncate">
                            {headline}
                        </span>
                    </span>
                    <span className="inline-flex items-center gap-1.5 shrink-0 text-[11px] text-[var(--avi-text-muted)]">
                        <span>
                            {tools.length} {tools.length === 1 ? 'step' : 'steps'}
                        </span>
                        <ChevronRight
                            className={`w-3.5 h-3.5 transition-transform ${expanded ? 'rotate-90' : ''}`}
                        />
                    </span>
                </button>

                {expanded && (
                    <div className="border-t border-[var(--avi-border)] divide-y divide-[var(--avi-border)]">
                        {tools.map((tool) => {
                            const hasOutput = Boolean(
                                tool.outputPreview && tool.outputPreview.trim()
                            );
                            const outputVisible = openOutputId === tool.id;
                            const normStatus = humanizeStatus(tool.status);
                            return (
                                <div key={tool.id} className="px-3 py-1.5 text-[11.5px]">
                                    <div className="flex items-center justify-between gap-2">
                                        <span className="inline-flex items-center gap-2 min-w-0 text-[var(--avi-text)]">
                                            <span
                                                className={`w-1.5 h-1.5 rounded-[1px] shrink-0 ${
                                                    normStatus === 'running' ? 'animate-pulse' : ''
                                                }`}
                                                style={{
                                                    backgroundColor: toolLedColor(tool.status),
                                                }}
                                            />
                                            <span className="truncate">
                                                {formatToolTitle(tool.title)}
                                            </span>
                                        </span>
                                        <div className="flex items-center gap-2 shrink-0">
                                            {hasOutput && (
                                                <button
                                                    type="button"
                                                    onClick={() =>
                                                        setOpenOutputId((prev) =>
                                                            prev === tool.id ? null : tool.id
                                                        )
                                                    }
                                                    className="text-[10.5px] text-[var(--avi-text-muted)] hover:text-[var(--avi-accent)] cursor-pointer"
                                                >
                                                    {outputVisible ? 'Hide details' : 'Details'}
                                                </button>
                                            )}
                                            <span className="text-[10.5px] text-[var(--avi-text-muted)] tabular-nums">
                                                {normStatus}
                                            </span>
                                        </div>
                                    </div>
                                    {outputVisible && tool.outputPreview && (
                                        <pre className="mt-1.5 p-2 rounded-[6px] border border-[var(--avi-border)] bg-[var(--avi-code-bg)] text-[10.5px] font-mono text-[var(--avi-text-secondary)] max-h-32 overflow-auto whitespace-pre-wrap selectable">
                                            {tool.outputPreview}
                                        </pre>
                                    )}
                                </div>
                            );
                        })}
                    </div>
                )}
            </div>
        );
    }
);

const LiveTokenCounter = ({ target }: { target: number }) => {
    const [displayed, setDisplayed] = useState(target);
    const displayedRef = useRef(target);

    useEffect(() => {
        let rafId = 0;
        const step = () => {
            const current = displayedRef.current;
            if (current === target) return;
            const diff = target - current;
            const delta =
                diff > 0
                    ? Math.max(1, Math.ceil(diff * 0.24))
                    : -Math.max(1, Math.ceil(Math.abs(diff) * 0.35));
            const next =
                diff > 0 ? Math.min(target, current + delta) : Math.max(target, current + delta);
            displayedRef.current = next;
            setDisplayed(next);
            if (next !== target) {
                rafId = window.requestAnimationFrame(step);
            }
        };
        rafId = window.requestAnimationFrame(step);
        return () => {
            if (rafId) window.cancelAnimationFrame(rafId);
        };
    }, [target]);

    return (
        <span className="font-pixel text-[10px] text-[var(--avi-text-muted)] tabular-nums">
            {displayed.toLocaleString()} tok
        </span>
    );
};

export const MessageFeed = memo(
    ({
        messages,
        activeTaskId,
        streamText,
        streamThinking,
        streamTools,
        streamUsage,
        pendingPermission,
        accentColor,
        onResolvePermission,
        onRetryLast,
    }: MessageFeedProps) => {
        const [copiedId, setCopiedId] = useState<string | null>(null);
        const [speakingId, setSpeakingId] = useState<string | null>(null);

        const handleCopy = async (id: string, text: string) => {
            await aviApi.copyToClipboard(text);
            setCopiedId(id);
            window.setTimeout(() => setCopiedId(null), 1400);
        };

        const handleToggleSpeak = async (id: string, text: string) => {
            if (speakingId === id) {
                await aviApi.stopSpeaking();
                setSpeakingId(null);
                return;
            }
            setSpeakingId(id);
            try {
                await aviApi.speakResponse(text);
            } finally {
                setSpeakingId((prev) => (prev === id ? null : prev));
            }
        };

        const liveEstimatedOutput = activeTaskId
            ? Math.max(0, Math.ceil((streamText.length + streamThinking.length) / 4))
            : 0;
        const liveTokenTarget = streamUsage
            ? streamUsage.inputTokens + Math.max(streamUsage.outputTokens, liveEstimatedOutput)
            : liveEstimatedOutput;

        return (
            <div className="flex flex-col gap-6">
                {messages.map((msg) => (
                    <div key={msg.id} className="group flex flex-col gap-2.5">
                        {msg.role === 'user' ? (
                            <div className="ml-auto max-w-[82%] rounded-[10px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] px-3.5 py-2.5 text-[13.5px] leading-relaxed text-[var(--avi-text)] selectable">
                                {msg.attachments.length > 0 && (
                                    <div className="flex flex-wrap gap-1.5 mb-2">
                                        {msg.attachments.map((att, idx) => (
                                            <span
                                                key={`${att.label}-${idx}`}
                                                className="inline-flex items-center gap-1 px-2 py-0.5 rounded-[5px] border border-[var(--avi-border)] bg-[var(--avi-surface)] text-[11px] text-[var(--avi-text-secondary)]"
                                            >
                                                {att.label}
                                            </span>
                                        ))}
                                    </div>
                                )}
                                <div className="whitespace-pre-wrap">{msg.content}</div>
                            </div>
                        ) : (
                            <div className="w-full flex flex-col gap-2.5">
                                {msg.thinking && (
                                    <details className="text-xs text-[var(--avi-text-muted)]">
                                        <summary className="cursor-pointer hover:text-[var(--avi-text-secondary)] w-fit text-[11.5px] font-medium">
                                            Thought process
                                        </summary>
                                        <div className="mt-1.5 pl-3 border-l border-[var(--avi-border-strong)] whitespace-pre-wrap text-[12px] text-[var(--avi-text-secondary)] max-w-[68ch]">
                                            {msg.thinking}
                                        </div>
                                    </details>
                                )}

                                <ToolActivityGroup tools={msg.tools} />

                                <div className="max-w-[68ch]">
                                    <MarkdownMessage content={msg.content} />
                                </div>

                                <div className="flex items-center gap-3 text-[11px] text-[var(--avi-text-muted)] opacity-0 group-hover:opacity-100 focus-within:opacity-100 transition-opacity">
                                    <button
                                        type="button"
                                        onClick={() => void handleCopy(msg.id, msg.content)}
                                        className="inline-flex items-center gap-1 hover:text-[var(--avi-text)] transition-colors cursor-pointer"
                                    >
                                        {copiedId === msg.id ? (
                                            <Check className="w-3 h-3 text-[var(--avi-success)]" />
                                        ) : (
                                            <Copy className="w-3 h-3" />
                                        )}
                                        <span>{copiedId === msg.id ? 'Copied' : 'Copy'}</span>
                                    </button>

                                    <button
                                        type="button"
                                        onClick={onRetryLast}
                                        className="inline-flex items-center gap-1 hover:text-[var(--avi-text)] transition-colors cursor-pointer"
                                    >
                                        <RotateCcw className="w-3 h-3" />
                                        <span>Retry</span>
                                    </button>

                                    <button
                                        type="button"
                                        onClick={() => void handleToggleSpeak(msg.id, msg.content)}
                                        className="inline-flex items-center gap-1 hover:text-[var(--avi-text)] transition-colors cursor-pointer"
                                    >
                                        {speakingId === msg.id ? (
                                            <VolumeX className="w-3 h-3 text-[var(--avi-accent)]" />
                                        ) : (
                                            <Volume2 className="w-3 h-3" />
                                        )}
                                        <span>{speakingId === msg.id ? 'Stop' : 'Speak'}</span>
                                    </button>

                                    {msg.usage && (
                                        <span className="ml-auto font-pixel text-[10px] tabular-nums">
                                            {msg.usage.totalTokens.toLocaleString()} tok
                                        </span>
                                    )}
                                </div>
                            </div>
                        )}
                    </div>
                ))}

                {activeTaskId && (
                    <div className="w-full flex flex-col gap-2.5">
                        {streamThinking && (
                            <div className="text-xs text-[var(--avi-text-muted)] pl-3 border-l border-[var(--avi-border-strong)] whitespace-pre-wrap max-w-[68ch]">
                                {streamThinking}
                            </div>
                        )}

                        <ToolActivityGroup tools={streamTools} live />

                        {pendingPermission && (
                            <div className="rounded-[10px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] p-3 flex flex-col gap-2.5 max-w-[68ch]">
                                <div className="flex items-center gap-2 text-xs font-medium text-[var(--avi-text)]">
                                    <ShieldAlert className="w-4 h-4 text-[var(--avi-warning)] shrink-0" />
                                    <span>Approval requested: {pendingPermission.title}</span>
                                </div>
                                {pendingPermission.commandPreview && (
                                    <pre className="text-[11px] font-mono text-[var(--avi-text-secondary)] bg-[var(--avi-code-bg)] p-2.5 rounded-[6px] border border-[var(--avi-border)] overflow-x-auto max-h-28 selectable">
                                        {pendingPermission.commandPreview}
                                    </pre>
                                )}
                                <div className="flex items-center gap-2">
                                    {pendingPermission.options.map((opt) => (
                                        <Button
                                            key={opt.optionId}
                                            size="sm"
                                            variant={
                                                opt.kind.startsWith('allow')
                                                    ? 'primary'
                                                    : 'secondary'
                                            }
                                            onClick={() =>
                                                onResolvePermission(
                                                    pendingPermission.requestId,
                                                    opt.optionId
                                                )
                                            }
                                        >
                                            {opt.name}
                                        </Button>
                                    ))}
                                </div>
                            </div>
                        )}

                        {streamText ? (
                            <div className="max-w-[68ch] flex flex-col gap-2">
                                <MarkdownMessage content={streamText} />
                                <div className="inline-flex items-center gap-2 text-[11px] text-[var(--avi-text-muted)]">
                                    <AviOrb state="executing" size={14} accentColor={accentColor} />
                                    <span>Streaming response</span>
                                    <span className="ml-2">
                                        <LiveTokenCounter target={liveTokenTarget} />
                                    </span>
                                </div>
                            </div>
                        ) : (
                            !pendingPermission && (
                                <div className="flex items-center gap-2.5 py-1">
                                    <AviOrb state="thinking" size={20} accentColor={accentColor} />
                                    <span className="text-xs text-[var(--avi-text-secondary)]">
                                        Thinking...
                                    </span>
                                    {liveTokenTarget > 0 && (
                                        <span className="ml-1">
                                            <LiveTokenCounter target={liveTokenTarget} />
                                        </span>
                                    )}
                                </div>
                            )
                        )}

                        {!streamText && pendingPermission && liveTokenTarget > 0 && (
                            <div>
                                <LiveTokenCounter target={liveTokenTarget} />
                            </div>
                        )}
                    </div>
                )}
            </div>
        );
    }
);
