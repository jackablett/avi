import { cn } from '@/shared/cn';

export interface SelectOption {
    value: string;
    label: string;
    hint?: string;
}

interface SelectMenuProps {
    value: string;
    options: SelectOption[];
    placeholder?: string;
    onChange: (value: string) => void;
    variant?: 'default' | 'toolbar';
    compact?: boolean;
    includeHints?: boolean;
    align?: 'left' | 'right';
    direction?: 'down' | 'up';
    className?: string;
    title?: string;
}

export const SelectMenu = ({
    value,
    options,
    placeholder = 'Select...',
    onChange,
    variant = 'default',
    compact = false,
    includeHints = false,
    className,
    title,
}: SelectMenuProps) => {
    const hasCurrent = options.some((o) => o.value === value);

    return (
        <select
            value={value}
            title={title}
            onChange={(e) => onChange(e.target.value)}
            className={cn(
                'h-7 text-xs font-medium text-[var(--avi-text)] cursor-pointer truncate max-w-full rounded-[6px]',
                variant === 'toolbar'
                    ? 'bg-transparent border border-transparent hover:bg-[var(--avi-surface-hover)] px-1.5'
                    : cn(
                          'border border-[var(--avi-border)] bg-[var(--avi-surface-solid)] hover:border-[var(--avi-border-strong)] shadow-2xs',
                          compact ? 'px-2' : 'px-2.5'
                      ),
                className
            )}
        >
            {!hasCurrent && <option value="">{placeholder}</option>}
            {options.map((opt) => (
                <option key={opt.value} value={opt.value}>
                    {includeHints && opt.hint ? `${opt.label} (${opt.hint})` : opt.label}
                </option>
            ))}
        </select>
    );
};
