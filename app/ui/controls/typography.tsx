import type { HTMLAttributes, ReactNode } from 'react';
import { cn } from '@/shared/cn';

type HeadingLevel = 1 | 2 | 3;

const HEADING_CLASSES: Record<HeadingLevel, string> = {
    1: 'text-[16px] font-semibold tracking-tight text-[var(--avi-text)]',
    2: 'text-[14px] font-semibold tracking-tight text-[var(--avi-text)]',
    3: 'text-[13px] font-medium text-[var(--avi-text)]',
};

interface HeadingProps extends HTMLAttributes<HTMLHeadingElement> {
    level?: HeadingLevel;
    display?: boolean;
    children: ReactNode;
}

export const Heading = ({
    level = 1,
    display = false,
    className,
    children,
    ...rest
}: HeadingProps) => {
    const classes = cn(HEADING_CLASSES[level], display && 'font-display', className);
    if (level === 2) {
        return (
            <h2 className={classes} {...rest}>
                {children}
            </h2>
        );
    }
    if (level === 3) {
        return (
            <h3 className={classes} {...rest}>
                {children}
            </h3>
        );
    }
    return (
        <h1 className={classes} {...rest}>
            {children}
        </h1>
    );
};

type TextVariant = 'body' | 'secondary' | 'muted' | 'caption' | 'pixel' | 'label';

const TEXT_CLASSES: Record<TextVariant, string> = {
    body: 'text-xs text-[var(--avi-text)]',
    secondary: 'text-xs text-[var(--avi-text-secondary)] leading-relaxed',
    muted: 'text-[11px] text-[var(--avi-text-muted)]',
    caption: 'text-[11.5px] text-[var(--avi-text-secondary)] leading-relaxed',
    pixel: 'font-pixel text-[10px] text-[var(--avi-text-muted)] tabular-nums',
    label: 'text-[11px] font-medium text-[var(--avi-text-secondary)]',
};

interface TextProps extends HTMLAttributes<HTMLSpanElement> {
    as?: 'p' | 'span' | 'div';
    variant?: TextVariant;
    children: ReactNode;
}

export const Text = ({
    as = 'span',
    variant = 'body',
    className,
    children,
    ...rest
}: TextProps) => {
    const classes = cn(TEXT_CLASSES[variant], className);
    if (as === 'p') {
        return (
            <p className={classes} {...rest}>
                {children}
            </p>
        );
    }
    if (as === 'div') {
        return (
            <div className={classes} {...rest}>
                {children}
            </div>
        );
    }
    return (
        <span className={classes} {...rest}>
            {children}
        </span>
    );
};

interface CodeTextProps extends HTMLAttributes<HTMLElement> {
    children: ReactNode;
}

export const CodeText = ({ className, children, ...rest }: CodeTextProps) => (
    <code
        className={cn(
            'font-mono text-[11px] text-[var(--avi-text-secondary)] bg-[var(--avi-code-bg)] px-1.5 py-0.5 rounded-[5px] border border-[var(--avi-border)]',
            className
        )}
        {...rest}
    >
        {children}
    </code>
);
