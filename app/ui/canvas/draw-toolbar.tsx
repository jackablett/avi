import { motion } from 'motion/react';
import { ArrowUpRight, CircleDot, PenTool, Send, Square, Trash2, X } from 'lucide-react';
import { Button, IconButton } from '@/ui/controls/button';

export type DrawTool = 'freehand_path' | 'highlight_rect' | 'arrow_pointer' | 'spotlight_ring';

interface DrawToolbarProps {
    safeTop: number;
    tool: DrawTool;
    color: string;
    swatches: string[];
    onSelectTool: (tool: DrawTool) => void;
    onPickColor: (color: string) => void;
    onClear: () => void;
    onSendToAvi: () => void;
    onClose: () => void;
}

export const DrawToolbar = ({
    safeTop,
    tool,
    color,
    swatches,
    onSelectTool,
    onPickColor,
    onClear,
    onSendToAvi,
    onClose,
}: DrawToolbarProps) => (
    <motion.div
        initial={{ opacity: 0, y: -14, scale: 0.96 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        exit={{ opacity: 0, y: -14, scale: 0.96 }}
        transition={{ type: 'spring', stiffness: 420, damping: 32 }}
        style={{ top: safeTop + 12 }}
        className="avi-popover fixed left-1/2 -translate-x-1/2 max-w-[calc(100vw-24px)] flex items-center gap-1.5 px-2 py-1.5 rounded-[12px] pointer-events-auto"
    >
        <IconButton
            active={tool === 'freehand_path'}
            onClick={() => onSelectTool('freehand_path')}
            title="Freehand pen"
        >
            <PenTool className="w-4 h-4" />
        </IconButton>
        <IconButton
            active={tool === 'highlight_rect'}
            onClick={() => onSelectTool('highlight_rect')}
            title="Highlight box"
        >
            <Square className="w-4 h-4" />
        </IconButton>
        <IconButton
            active={tool === 'arrow_pointer'}
            onClick={() => onSelectTool('arrow_pointer')}
            title="Arrow pointer"
        >
            <ArrowUpRight className="w-4 h-4" />
        </IconButton>
        <IconButton
            active={tool === 'spotlight_ring'}
            onClick={() => onSelectTool('spotlight_ring')}
            title="Spotlight ring"
        >
            <CircleDot className="w-4 h-4" />
        </IconButton>

        <div className="w-px h-5 bg-[var(--avi-border)] mx-1" />

        <div className="flex items-center gap-2.5 px-1.5">
            {swatches.map((swatch) => (
                <button
                    key={swatch}
                    type="button"
                    aria-label={`Color ${swatch}`}
                    onClick={() => onPickColor(swatch)}
                    className="w-4 h-4 rounded-full transition-shadow cursor-pointer shrink-0"
                    style={{
                        backgroundColor: swatch,
                        boxShadow:
                            color === swatch
                                ? `0 0 0 1.5px var(--avi-surface-solid), 0 0 0 3px ${swatch}`
                                : 'inset 0 0 0 1px rgba(128, 128, 128, 0.25)',
                    }}
                />
            ))}
            <label
                title="Custom ink color"
                className="relative w-4 h-4 rounded-full cursor-pointer overflow-hidden shrink-0"
                style={{
                    background:
                        'conic-gradient(#FF453A, #FF9F0A, #30D158, #30B0C7, #0A84FF, #AF52DE, #FF2D55, #FF453A)',
                    boxShadow: 'inset 0 0 0 1px rgba(128, 128, 128, 0.25)',
                }}
            >
                <input
                    type="color"
                    aria-label="Custom ink color"
                    value={color}
                    onChange={(e) => onPickColor(e.target.value)}
                    className="opacity-0 absolute inset-0 w-full h-full cursor-pointer"
                />
            </label>
        </div>

        <div className="w-px h-5 bg-[var(--avi-border)] mx-1" />

        <Button
            variant="ghost"
            size="sm"
            icon={<Trash2 className="w-3.5 h-3.5" />}
            onClick={onClear}
        >
            Clear
        </Button>

        <Button
            variant="primary"
            size="sm"
            icon={<Send className="w-3.5 h-3.5" />}
            onClick={onSendToAvi}
        >
            Ask avi.
        </Button>

        <IconButton onClick={onClose} title="Exit drawing (Esc)">
            <X className="w-4 h-4" />
        </IconButton>
    </motion.div>
);
