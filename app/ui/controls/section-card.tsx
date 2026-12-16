import type { ReactNode } from 'react';
import { cn } from '@/shared/cn';
import { Switch } from './switch';
import { Heading, Text } from './typography';

export const SectionHeader = ({ title, subtitle }: { title: string; subtitle: string }) => (
    <div className="mb-3.5">
        <Heading level={1}>{title}</Heading>
        <Text as="p" variant="secondary" className="mt-0.5">
            {subtitle}
        </Text>
    </div>
);

export const SurfaceCard = ({
    children,
    className,
}: {
    children: ReactNode;
    className?: string;
}) => (
    <div
        className={cn(
            'rounded-[11px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] p-4 mb-4',
            className
        )}
    >
        {children}
    </div>
);

export const SurfaceGroup = ({
    children,
    className,
}: {
    children: ReactNode;
    className?: string;
}) => (
    <div
        className={cn(
            'rounded-[11px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] px-4 py-1 mb-4',
            className
        )}
    >
        {children}
    </div>
);

export const SettingRow = ({
    title,
    description,
    control,
    inline = false,
}: {
    title: string;
    description?: string;
    control: ReactNode;
    inline?: boolean;
}) => (
    <div
        className={cn(
            inline
                ? 'flex items-center justify-between gap-4'
                : 'flex flex-col sm:flex-row sm:items-center justify-between gap-3 sm:gap-6',
            'py-3 border-b border-[var(--avi-border)] last:border-b-0'
        )}
    >
        <div className="space-y-0.5 min-w-0 flex-1">
            <Heading level={3}>{title}</Heading>
            {description && (
                <Text as="div" variant="caption">
                    {description}
                </Text>
            )}
        </div>
        <div className="shrink-0 max-w-full">{control}</div>
    </div>
);

export const ToggleRow = ({
    title,
    description,
    checked,
    onChange,
}: {
    title: string;
    description: string;
    checked: boolean;
    onChange: (next: boolean) => void;
}) => (
    <SettingRow
        inline
        title={title}
        description={description}
        control={<Switch checked={checked} onChange={onChange} ariaLabel={title} />}
    />
);
