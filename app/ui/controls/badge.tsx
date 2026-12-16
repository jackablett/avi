import type { HTMLAttributes, ReactNode } from 'react';
import { cn } from '@/shared/cn';

export type StatusTone = 'neutral' | 'accent' | 'success' | 'warning' | 'danger';
export type BadgeVariant = 'default' | 'surface' | 'accent' | 'pixel';

const DOT_CLASSES: Record<StatusTone, string> = {
    neutral: 'bg-[var(--avi-text-muted)]',
    accent: 'bg-[var(--avi-accent)]',
    success: 'bg-[#34c759]/80',
    warning: 'bg-[#ff9f0a]/85',
    danger: 'bg-[#ff453a]/80',
};

const VARIANT_CLASSES: Record<BadgeVariant, string> = {
    default: 'border-[var(--avi-border)] bg-[var(--avi-surface)] text-[var(--avi-text-secondary)]',
    surface:
        'border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] text-[var(--avi-text-secondary)]',
    accent: 'border-[var(--avi-border)] bg-[var(--avi-accent-soft)] text-[var(--avi-text)]',
    pixel: 'border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] font-pixel text-[10px] text-[var(--avi-text-secondary)]',
};

interface StatusDotProps extends HTMLAttributes<HTMLSpanElement> {
    tone?: StatusTone;
    pulse?: boolean;
}

export const StatusDot = ({
    tone = 'neutral',
    pulse = false,
    className,
    ...rest
}: StatusDotProps) => (
    <span
        className={cn(
            'w-1.5 h-1.5 rounded-[1px] shrink-0 inline-block',
            DOT_CLASSES[tone],
            pulse && 'animate-pulse',
            className
        )}
        {...rest}
    />
);

interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
    variant?: BadgeVariant;
    dot?: StatusTone;
    pulseDot?: boolean;
    icon?: ReactNode;
    children: ReactNode;
}

export const Badge = ({
    variant = 'default',
    dot,
    pulseDot = false,
    icon,
    className,
    children,
    ...rest
}: BadgeProps) => (
    <span
        className={cn(
            'inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[6px] border text-[11px] font-medium shrink-0',
            VARIANT_CLASSES[variant],
            className
        )}
        {...rest}
    >
        {dot && <StatusDot tone={dot} pulse={pulseDot} />}
        {icon}
        {children}
    </span>
);
