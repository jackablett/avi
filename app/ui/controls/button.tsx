import type { ButtonHTMLAttributes, ReactNode } from 'react';
import { cn } from '@/shared/cn';

type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';
type ButtonSize = 'xs' | 'sm' | 'md';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
    variant?: ButtonVariant;
    size?: ButtonSize;
    icon?: ReactNode;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
    primary: 'bg-[var(--avi-accent)] text-[var(--avi-accent-fg)] font-medium hover:brightness-105',
    secondary:
        'bg-[var(--avi-surface)] text-[var(--avi-text)] border border-[var(--avi-border-strong)] hover:bg-[var(--avi-surface-hover)]',
    ghost: 'bg-transparent text-[var(--avi-text-secondary)] hover:text-[var(--avi-text)] hover:bg-[var(--avi-surface-hover)]',
    danger: 'bg-[color-mix(in_srgb,var(--avi-danger)_16%,transparent)] text-[var(--avi-danger)] font-medium hover:bg-[color-mix(in_srgb,var(--avi-danger)_24%,transparent)]',
};

const SIZE_CLASSES: Record<ButtonSize, string> = {
    xs: 'h-6 px-2 text-[11px] rounded-[5px] gap-1',
    sm: 'h-7 px-2.5 text-xs rounded-[6px] gap-1.5',
    md: 'h-8 px-3.5 text-[12.5px] rounded-[7px] gap-1.5',
};

export const Button = ({
    variant = 'secondary',
    size = 'sm',
    icon,
    className,
    children,
    type = 'button',
    ...rest
}: ButtonProps) => (
    <button
        type={type}
        className={cn(
            'inline-flex items-center justify-center font-medium transition-colors active:scale-[0.985] disabled:opacity-40 disabled:pointer-events-none cursor-pointer shrink-0',
            VARIANT_CLASSES[variant],
            SIZE_CLASSES[size],
            className
        )}
        {...rest}
    >
        {icon}
        {children}
    </button>
);

interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
    active?: boolean;
    size?: 'sm' | 'md';
    children: ReactNode;
}

export const IconButton = ({
    active = false,
    size = 'md',
    className,
    children,
    type = 'button',
    ...rest
}: IconButtonProps) => (
    <button
        type={type}
        className={cn(
            size === 'sm' ? 'w-6 h-6 rounded-[6px]' : 'w-7 h-7 rounded-[7px]',
            'inline-flex items-center justify-center transition-colors cursor-pointer shrink-0 disabled:opacity-40 disabled:pointer-events-none',
            active
                ? 'bg-[var(--avi-surface-hover)] text-[var(--avi-text)]'
                : 'text-[var(--avi-text-secondary)] hover:text-[var(--avi-text)] hover:bg-[var(--avi-surface-hover)]',
            className
        )}
        {...rest}
    >
        {children}
    </button>
);
