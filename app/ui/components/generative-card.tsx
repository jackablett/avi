import { useEffect, useState, type PointerEvent } from 'react';
import { motion } from 'motion/react';
import { Check, Copy, Maximize2, Minimize2, Pin, PinOff, X } from 'lucide-react';
import type { GenerativeAction, GenerativeCard } from '@/api/types';
import { hexToRgba } from '@/shared/accent';
import { IconButton } from '@/ui/controls/button';
import { BlockRenderer } from './generative/block-renderer';
import { resolveToneColor } from './generative/tone';

interface GenerativeCardViewProps {
    card: GenerativeCard;
    accentColor: string;
    ox: number;
    oy: number;
    floating?: boolean;
    onMove?: (id: string, x: number, y: number) => void;
    onPin?: (id: string, pinned: boolean) => void;
    onExpand?: (id: string, expanded: boolean) => void;
    onDismiss?: (id: string) => void;
    onAction: (action: GenerativeAction) => void;
    cardRef?: (el: HTMLDivElement | null) => void;
}

export const GenerativeCardView = ({
    card,
    accentColor,
    ox,
    oy,
    floating = true,
    onMove,
    onPin,
    onExpand,
    onDismiss,
    onAction,
    cardRef,
}: GenerativeCardViewProps) => {
    const [dragging, setDragging] = useState(false);
    const [copiedAll, setCopiedAll] = useState(false);
    const [dragOffset, setDragOffset] = useState<{ dx: number; dy: number } | null>(null);
    const [animateBuild] = useState(
        () => floating && Math.abs(Date.now() - card.createdAtMs) < 8000
    );
    const [showBlueprint, setShowBlueprint] = useState(animateBuild);
    const cardAccent = resolveToneColor(card.tone, accentColor);

    useEffect(() => {
        if (!animateBuild) return;
        const timer = window.setTimeout(() => setShowBlueprint(false), 920);
        return () => window.clearTimeout(timer);
    }, [animateBuild]);

    const width = card.expanded ? Math.max(card.width, 620) : card.width;
    const left = floating ? card.x - ox : undefined;
    const top = floating ? card.y - oy : undefined;

    const handleHeaderPointerDown = (ev: PointerEvent<HTMLDivElement>) => {
        if (!floating || !onMove) return;
        if ((ev.target as HTMLElement).closest('button')) return;
        ev.currentTarget.setPointerCapture(ev.pointerId);
        setDragging(true);
        setDragOffset({ dx: ev.clientX - (card.x - ox), dy: ev.clientY - (card.y - oy) });
    };

    const handleHeaderPointerMove = (ev: PointerEvent<HTMLDivElement>) => {
        if (!dragging || !dragOffset || !onMove) return;
        onMove(card.id, ev.clientX - dragOffset.dx + ox, ev.clientY - dragOffset.dy + oy);
    };

    const handleHeaderPointerUp = () => {
        setDragging(false);
        setDragOffset(null);
    };

    const handleCopySummary = () => {
        const summary = `${card.title}\n${card.subtitle ? `${card.subtitle}\n` : ''}${JSON.stringify(card.blocks, null, 2)}`;
        onAction({ do: 'copy', value: summary });
        setCopiedAll(true);
        window.setTimeout(() => setCopiedAll(false), 1200);
    };

    return (
        <motion.div
            ref={cardRef}
            initial={
                animateBuild
                    ? {
                          opacity: 0,
                          scale: 0.9,
                          y: 12,
                      }
                    : { opacity: 0, scale: 0.96, y: 8 }
            }
            animate={{
                opacity: 1,
                scale: 1,
                y: 0,
            }}
            exit={{
                opacity: 0,
                scale: 0.94,
                y: 8,
                transition: { duration: 0.16, ease: [0.32, 0, 0.67, 0] },
            }}
            transition={{ type: 'spring', stiffness: 420, damping: 30, mass: 0.85 }}
            style={{
                ...(floating ? { left, top, width, position: 'fixed' } : { width: '100%' }),
                transformOrigin: 'top left',
            }}
            className="avi-card rounded-[12px] overflow-hidden flex flex-col max-h-[76vh] pointer-events-auto relative"
        >
            {showBlueprint && (
                <motion.div
                    initial={{ opacity: 0.95 }}
                    animate={{ opacity: 0 }}
                    transition={{ delay: 0.55, duration: 0.34 }}
                    className="absolute inset-0 pointer-events-none z-20 rounded-[12px]"
                    style={{
                        border: `1.5px dashed ${hexToRgba(cardAccent, 0.72)}`,
                        boxShadow: `inset 0 0 18px ${hexToRgba(cardAccent, 0.14)}`,
                    }}
                >
                    <span
                        className="absolute top-1 left-1 w-2 h-2 rounded-[1px]"
                        style={{ backgroundColor: cardAccent }}
                    />
                    <span
                        className="absolute top-1 right-1 w-2 h-2 rounded-[1px]"
                        style={{ backgroundColor: cardAccent }}
                    />
                    <span
                        className="absolute bottom-1 left-1 w-2 h-2 rounded-[1px]"
                        style={{ backgroundColor: cardAccent }}
                    />
                    <span
                        className="absolute bottom-1 right-1 w-2 h-2 rounded-[1px]"
                        style={{ backgroundColor: cardAccent }}
                    />
                    <motion.div
                        initial={{ top: '-12%', opacity: 0.85 }}
                        animate={{ top: '108%', opacity: 0 }}
                        transition={{ duration: 0.62, delay: 0.14, ease: [0.22, 1, 0.36, 1] }}
                        className="absolute inset-x-0 h-8 pointer-events-none"
                        style={{
                            background: `linear-gradient(180deg, transparent, ${hexToRgba(cardAccent, 0.2)}, transparent)`,
                        }}
                    />
                </motion.div>
            )}

            <motion.div
                initial={animateBuild ? { opacity: 0, y: -6 } : false}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.28, delay: animateBuild ? 0.2 : 0 }}
                onPointerDown={handleHeaderPointerDown}
                onPointerMove={handleHeaderPointerMove}
                onPointerUp={handleHeaderPointerUp}
                className={`px-3.5 py-2.5 border-b border-[var(--avi-border)] flex items-center justify-between gap-2.5 shrink-0 ${
                    floating ? 'cursor-grab active:cursor-grabbing' : ''
                }`}
            >
                <div className="flex items-center gap-2.5 min-w-0">
                    <span
                        className="w-2 h-2 rounded-[1px] shrink-0"
                        style={{ backgroundColor: cardAccent }}
                    />
                    <div className="min-w-0">
                        <div className="text-[13px] font-semibold tracking-tight text-[var(--avi-text)] leading-snug line-clamp-2">
                            {card.title}
                        </div>
                        {card.subtitle && (
                            <div className="text-[11px] text-[var(--avi-text-muted)] truncate">
                                {card.subtitle}
                            </div>
                        )}
                    </div>
                </div>

                <div className="flex items-center gap-0.5 shrink-0">
                    <IconButton size="sm" onClick={handleCopySummary} title="Copy card content">
                        {copiedAll ? (
                            <Check className="w-3.5 h-3.5 text-[var(--avi-success)]" />
                        ) : (
                            <Copy className="w-3.5 h-3.5" />
                        )}
                    </IconButton>

                    {onPin && (
                        <IconButton
                            size="sm"
                            active={card.pinned}
                            onClick={() => onPin(card.id, !card.pinned)}
                            title={card.pinned ? 'Unpin card' : 'Pin card'}
                            style={
                                card.pinned
                                    ? {
                                          backgroundColor: hexToRgba(cardAccent, 0.14),
                                          color: cardAccent,
                                      }
                                    : undefined
                            }
                        >
                            {card.pinned ? (
                                <Pin className="w-3.5 h-3.5" />
                            ) : (
                                <PinOff className="w-3.5 h-3.5" />
                            )}
                        </IconButton>
                    )}

                    {onExpand && (
                        <IconButton
                            size="sm"
                            active={card.expanded}
                            onClick={() => onExpand(card.id, !card.expanded)}
                            title={card.expanded ? 'Compact view' : 'Expand view'}
                        >
                            {card.expanded ? (
                                <Minimize2 className="w-3.5 h-3.5" />
                            ) : (
                                <Maximize2 className="w-3.5 h-3.5" />
                            )}
                        </IconButton>
                    )}

                    {onDismiss && (
                        <IconButton size="sm" onClick={() => onDismiss(card.id)} title="Close card">
                            <X className="w-3.5 h-3.5" />
                        </IconButton>
                    )}
                </div>
            </motion.div>

            <div className="p-3.5 overflow-y-auto avi-scroll flex flex-col gap-3">
                {card.blocks.map((block, idx) => (
                    <motion.div
                        key={idx}
                        initial={animateBuild ? { opacity: 0, y: 12, scale: 0.97 } : false}
                        animate={{ opacity: 1, y: 0, scale: 1 }}
                        transition={
                            animateBuild
                                ? {
                                      type: 'spring',
                                      stiffness: 360,
                                      damping: 28,
                                      delay: 0.34 + idx * 0.085,
                                  }
                                : { duration: 0 }
                        }
                    >
                        <BlockRenderer
                            block={block}
                            blockIndex={idx}
                            animateBuild={animateBuild}
                            accentColor={cardAccent}
                            onAction={onAction}
                        />
                    </motion.div>
                ))}
            </div>
        </motion.div>
    );
};
