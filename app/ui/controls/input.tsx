import type { InputHTMLAttributes } from 'react';
import { cn } from '@/shared/cn';

interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
    mono?: boolean;
}

export const Input = ({ mono = false, className, ...rest }: InputProps) => (
    <input
        className={cn(
            'w-full h-7 rounded-[6px] bg-[var(--avi-surface-solid)] border border-[var(--avi-border)] px-2.5 text-xs text-[var(--avi-text)] placeholder:text-[var(--avi-text-muted)] transition-colors focus:border-[var(--avi-accent)] outline-none',
            mono && 'font-mono',
            className
        )}
        {...rest}
    />
);
