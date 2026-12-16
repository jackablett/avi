import { motion } from 'motion/react';
import { readCachedAccent } from '@/shared/accent';
import type { AppStateKind } from '@/api/types';
import { AviOrb } from './avi-orb';

interface AviSplashProps {
    status?: string;
    subtitle?: string;
    state?: AppStateKind;
    progress?: number | null;
    overlay?: boolean;
    accentColor?: string;
    onRetry?: () => void;
    onSkip?: () => void;
}

export const AviSplash = ({
    status = 'Starting avi.',
    subtitle = 'Always within reach.',
    state = 'thinking',
    progress = null,
    overlay = false,
    accentColor,
    onRetry,
    onSkip,
}: AviSplashProps) => (
    <motion.div
        data-tauri-drag-region
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: 0.18 }}
        className={`w-full h-full flex flex-col items-center justify-center px-6 select-none ${
            overlay
                ? 'fixed inset-0 z-50 bg-[var(--avi-content-bg)]'
                : 'w-screen h-screen bg-[var(--avi-content-bg)]'
        }`}
    >
        <div className="flex flex-col items-center text-center gap-4 max-w-xs w-full pointer-events-none">
            <AviOrb state={state} size={56} accentColor={accentColor ?? readCachedAccent()} />

            <div className="space-y-1">
                <div className="text-xl font-display font-bold tracking-tight text-[var(--avi-text)]">
                    avi.
                </div>
                <div className="text-xs font-medium text-[var(--avi-text-secondary)]">{status}</div>
                {subtitle && (
                    <div className="text-[11px] text-[var(--avi-text-muted)]">{subtitle}</div>
                )}
            </div>

            <div className="w-40 h-1 rounded-full bg-[var(--avi-border)] overflow-hidden relative">
                {typeof progress === 'number' ? (
                    <motion.div
                        className="h-full rounded-full bg-[var(--avi-accent)]"
                        initial={{ width: 0 }}
                        animate={{ width: `${Math.min(100, Math.max(4, progress * 100))}%` }}
                        transition={{ duration: 0.25, ease: 'easeOut' }}
                    />
                ) : (
                    <motion.div
                        className="h-full w-2/5 rounded-full bg-[var(--avi-accent)]"
                        animate={{ x: ['-100%', '260%'] }}
                        transition={{ duration: 1.2, repeat: Infinity, ease: 'easeInOut' }}
                    />
                )}
            </div>

            {(onRetry || onSkip) && (
                <div className="flex items-center gap-2 pt-1 pointer-events-auto">
                    {onRetry && (
                        <button
                            type="button"
                            onClick={onRetry}
                            className="h-7 px-3 rounded-[8px] text-[11px] font-medium bg-[var(--avi-surface-elevated)] border border-[var(--avi-border)] text-[var(--avi-text)] hover:brightness-110 cursor-pointer"
                        >
                            Retry
                        </button>
                    )}
                    {onSkip && (
                        <button
                            type="button"
                            onClick={onSkip}
                            className="h-7 px-3 rounded-[8px] text-[11px] font-medium text-[var(--avi-text-secondary)] hover:text-[var(--avi-text)] cursor-pointer"
                        >
                            Continue anyway
                        </button>
                    )}
                </div>
            )}
        </div>
    </motion.div>
);
