import type { HealthLevel } from '@/api/types';
import { Badge, type StatusTone } from '@/ui/controls/badge';

interface ProviderBadgeProps {
    level: HealthLevel;
    label?: string;
}

const LEVEL_STYLES: Record<HealthLevel, { tone: StatusTone; defaultLabel: string }> = {
    ready: {
        tone: 'success',
        defaultLabel: 'Ready',
    },
    missing_binary: {
        tone: 'neutral',
        defaultLabel: 'Not installed',
    },
    missing_api_key: {
        tone: 'warning',
        defaultLabel: 'Key needed',
    },
    auth_required: {
        tone: 'warning',
        defaultLabel: 'Sign in needed',
    },
    disabled: {
        tone: 'neutral',
        defaultLabel: 'Disabled',
    },
    unavailable: {
        tone: 'danger',
        defaultLabel: 'Offline',
    },
};

const simplifyStatusLabel = (level: HealthLevel, raw?: string): string => {
    if (!raw) return LEVEL_STYLES[level].defaultLabel;
    const trimmed = raw.trim();
    const lower = trimmed.toLowerCase();
    if (
        level === 'unavailable' &&
        (lower.includes('error sending request') ||
            lower.includes('http://') ||
            lower.includes('https://') ||
            lower.includes('connection refused'))
    ) {
        return 'Offline';
    }
    if (lower.endsWith(' ready')) {
        return 'Ready';
    }
    if (trimmed.length > 26) {
        return LEVEL_STYLES[level].defaultLabel;
    }
    return trimmed;
};

export const ProviderBadge = ({ level, label }: ProviderBadgeProps) => {
    const style = LEVEL_STYLES[level];
    const displayLabel = simplifyStatusLabel(level, label);
    return (
        <Badge title={label} dot={style.tone} className="max-w-[180px]">
            <span className="truncate">{displayLabel}</span>
        </Badge>
    );
};
