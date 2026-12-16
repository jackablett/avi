import { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { Check, Pencil, Search, Trash2, X } from 'lucide-react';
import { cn } from '@/shared/cn';
import type { ConversationSummary } from '@/api/types';
import { StatusDot } from '@/ui/controls/badge';
import { Button } from '@/ui/controls/button';
import { Input } from '@/ui/controls/input';
import { Text } from '@/ui/controls/typography';

interface HistoryDrawerProps {
    open: boolean;
    conversations: ConversationSummary[];
    activeConvId: string | null;
    searchQuery: string;
    searching: boolean;
    onSearchChange: (q: string) => void;
    onSelect: (conv: ConversationSummary) => void;
    onRename: (id: string, title: string) => Promise<void>;
    onRequestDelete: (conv: ConversationSummary) => void;
    onRequestClearAll: () => void;
}

const formatRelativeTime = (iso: string): string => {
    const ts = Date.parse(iso);
    if (Number.isNaN(ts)) return '';
    const diffSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
    if (diffSec < 60) return 'now';
    const diffMin = Math.floor(diffSec / 60);
    if (diffMin < 60) return `${diffMin}m ago`;
    const diffHr = Math.floor(diffMin / 60);
    if (diffHr < 24) return `${diffHr}h ago`;
    const diffDay = Math.floor(diffHr / 24);
    if (diffDay < 7) return `${diffDay}d ago`;
    return new Date(ts).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
};

export const HistoryDrawer = ({
    open,
    conversations,
    activeConvId,
    searchQuery,
    searching,
    onSearchChange,
    onSelect,
    onRename,
    onRequestDelete,
    onRequestClearAll,
}: HistoryDrawerProps) => {
    const [editingId, setEditingId] = useState<string | null>(null);
    const [draftTitle, setDraftTitle] = useState('');
    const editInputRef = useRef<HTMLInputElement | null>(null);

    useEffect(() => {
        if (editingId) {
            window.setTimeout(() => {
                editInputRef.current?.focus();
                editInputRef.current?.select();
            }, 15);
        }
    }, [editingId]);

    const startRename = (conv: ConversationSummary) => {
        setEditingId(conv.id);
        setDraftTitle(conv.title || '');
    };

    const commitRename = async (conv: ConversationSummary) => {
        const trimmed = draftTitle.trim();
        setEditingId(null);
        if (!trimmed || trimmed === conv.title) return;
        await onRename(conv.id, trimmed);
    };

    return (
        <AnimatePresence initial={false}>
            {open && (
                <motion.aside
                    initial={{ width: 0, opacity: 0 }}
                    animate={{ width: 248, opacity: 1 }}
                    exit={{ width: 0, opacity: 0 }}
                    transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
                    className="border-r border-[var(--avi-border)] bg-[var(--avi-toolbar-bg)] overflow-hidden shrink-0 h-full"
                >
                    <div className="w-[248px] h-full flex flex-col">
                        <div className="px-3 pt-2.5 pb-2 border-b border-[var(--avi-border)] flex flex-col gap-2 shrink-0">
                            <div className="flex items-center justify-between gap-2">
                                <Text variant="label" className="text-xs">
                                    Chats
                                </Text>
                                {conversations.length > 0 && (
                                    <Button
                                        variant="ghost"
                                        size="xs"
                                        icon={<Trash2 className="w-3 h-3" />}
                                        onClick={onRequestClearAll}
                                        title="Clear all chats"
                                        className="hover:text-[var(--avi-danger)]"
                                    >
                                        Clear all
                                    </Button>
                                )}
                            </div>

                            <div className="relative flex items-center">
                                <Search className="w-3.5 h-3.5 text-[var(--avi-text-muted)] absolute left-2.5 pointer-events-none" />
                                <Input
                                    type="text"
                                    value={searchQuery}
                                    onChange={(e) => onSearchChange(e.target.value)}
                                    placeholder="Search chats..."
                                    aria-label="Search chats"
                                    className="pl-7 pr-6 rounded-[7px] bg-[var(--avi-surface-elevated)] text-[11.5px]"
                                />
                                {searchQuery && (
                                    <button
                                        type="button"
                                        aria-label="Clear search"
                                        onClick={() => onSearchChange('')}
                                        className="absolute right-1.5 p-0.5 rounded text-[var(--avi-text-muted)] hover:text-[var(--avi-text)] cursor-pointer"
                                    >
                                        <X className="w-3 h-3" />
                                    </button>
                                )}
                            </div>
                        </div>

                        <div className="flex-1 min-h-0 overflow-y-auto avi-scroll px-2 py-2 flex flex-col gap-1">
                            {conversations.length === 0 && (
                                <div className="px-2 py-6 text-center text-[11.5px] text-[var(--avi-text-muted)]">
                                    {searching
                                        ? 'Searching chats...'
                                        : searchQuery.trim()
                                          ? `No chats match "${searchQuery.trim()}"`
                                          : 'No saved chats'}
                                </div>
                            )}

                            {conversations.map((conv) => {
                                const isActive = activeConvId === conv.id;
                                const isEditing = editingId === conv.id;
                                const titleText = conv.title || 'Untitled chat';

                                return (
                                    <div
                                        key={conv.id}
                                        className={cn(
                                            'group relative flex items-center gap-2.5 rounded-[8px] pl-3.5 pr-2.5 py-2 text-xs transition-colors',
                                            isActive
                                                ? 'bg-[var(--avi-accent-soft)] text-[var(--avi-text)]'
                                                : 'text-[var(--avi-text-secondary)] hover:bg-[var(--avi-surface-hover)] hover:text-[var(--avi-text)]'
                                        )}
                                    >
                                        <StatusDot
                                            tone={isActive ? 'accent' : 'neutral'}
                                            className={!isActive ? 'opacity-0' : undefined}
                                        />

                                        {isEditing ? (
                                            <div className="flex-1 min-w-0 flex items-center gap-1">
                                                <input
                                                    ref={editInputRef}
                                                    type="text"
                                                    value={draftTitle}
                                                    onChange={(e) => setDraftTitle(e.target.value)}
                                                    onBlur={() => void commitRename(conv)}
                                                    onKeyDown={(e) => {
                                                        if (e.key === 'Enter') {
                                                            e.preventDefault();
                                                            void commitRename(conv);
                                                        } else if (e.key === 'Escape') {
                                                            e.preventDefault();
                                                            e.stopPropagation();
                                                            setEditingId(null);
                                                        }
                                                    }}
                                                    className="w-full h-6 px-1.5 rounded-[5px] border border-[var(--avi-accent)] bg-[var(--avi-surface)] text-xs text-[var(--avi-text)] focus:outline-none"
                                                />
                                                <button
                                                    type="button"
                                                    aria-label="Save chat name"
                                                    onMouseDown={(e) => {
                                                        e.preventDefault();
                                                        void commitRename(conv);
                                                    }}
                                                    className="p-0.5 text-[var(--avi-accent)] hover:opacity-80 cursor-pointer shrink-0"
                                                >
                                                    <Check className="w-3.5 h-3.5" />
                                                </button>
                                            </div>
                                        ) : (
                                            <>
                                                <button
                                                    type="button"
                                                    onClick={() => onSelect(conv)}
                                                    onDoubleClick={() => startRename(conv)}
                                                    title={`${titleText} (double-click to rename)`}
                                                    className="flex-1 min-w-0 text-left cursor-pointer"
                                                >
                                                    <div
                                                        className={`truncate ${isActive ? 'font-medium' : ''}`}
                                                    >
                                                        {titleText}
                                                    </div>
                                                    <div className="flex items-center gap-1.5 text-[10px] text-[var(--avi-text-muted)] mt-0.5 tabular-nums">
                                                        <span>
                                                            {formatRelativeTime(conv.updatedAt)}
                                                        </span>
                                                        <span>·</span>
                                                        <span>
                                                            {conv.messageCount}{' '}
                                                            {conv.messageCount === 1
                                                                ? 'msg'
                                                                : 'msgs'}
                                                        </span>
                                                    </div>
                                                </button>

                                                <div className="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 focus-within:opacity-100 transition-opacity shrink-0">
                                                    <button
                                                        type="button"
                                                        aria-label="Rename chat"
                                                        title="Rename chat"
                                                        onClick={(e) => {
                                                            e.stopPropagation();
                                                            startRename(conv);
                                                        }}
                                                        className="p-1 rounded-[5px] text-[var(--avi-text-muted)] hover:text-[var(--avi-text)] hover:bg-[var(--avi-surface)] cursor-pointer"
                                                    >
                                                        <Pencil className="w-3 h-3" />
                                                    </button>
                                                    <button
                                                        type="button"
                                                        aria-label="Delete chat"
                                                        title="Delete chat"
                                                        onClick={(e) => {
                                                            e.stopPropagation();
                                                            onRequestDelete(conv);
                                                        }}
                                                        className="p-1 rounded-[5px] text-[var(--avi-text-muted)] hover:text-[var(--avi-danger)] hover:bg-[var(--avi-surface)] cursor-pointer"
                                                    >
                                                        <Trash2 className="w-3 h-3" />
                                                    </button>
                                                </div>
                                            </>
                                        )}
                                    </div>
                                );
                            })}
                        </div>
                    </div>
                </motion.aside>
            )}
        </AnimatePresence>
    );
};
