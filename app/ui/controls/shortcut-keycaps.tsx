import { cn } from '@/shared/cn';
import { formatShortcutParts } from '@/shared/shortcuts';

interface ShortcutKeycapsProps {
    shortcut: string;
    platform?: string | null;
    className?: string;
}

export const ShortcutKeycaps = ({ shortcut, platform, className }: ShortcutKeycapsProps) => {
    const parts = formatShortcutParts(shortcut, platform);
    if (parts.length === 0) {
        return null;
    }

    return (
        <span className={cn('inline-flex items-center gap-1', className)}>
            {parts.map((part, idx) => (
                <kbd
                    key={`${part}-${idx}`}
                    className="inline-flex items-center justify-center min-w-[20px] h-5 px-1.5 rounded-[5px] border border-[var(--avi-border-strong)] bg-[var(--avi-surface)] font-pixel text-[10px] font-medium text-[var(--avi-text)]"
                >
                    {part}
                </kbd>
            ))}
        </span>
    );
};
