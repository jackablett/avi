import { useEffect, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { Download } from 'lucide-react';
import { aviApi } from '@/api/client';
import type { AppUpdateInfo, UpdateProgressEvent } from '@/api/types';
import { subscribeTauriEvent } from '@/shared/tauri-events';
import { Badge } from '@/ui/controls/badge';
import { Button } from '@/ui/controls/button';
import { AviOrb } from './avi-orb';

interface UpdateDialogProps {
    update: AppUpdateInfo | null;
    accentColor?: string;
    onClose: () => void;
    onSkipVersion?: (version: string) => void;
    onInstalled?: (message: string) => void;
}

export const UpdateDialog = ({
    update,
    accentColor,
    onClose,
    onSkipVersion,
    onInstalled,
}: UpdateDialogProps) => {
    const [installing, setInstalling] = useState(false);
    const [progress, setProgress] = useState<UpdateProgressEvent | null>(null);
    const [errorText, setErrorText] = useState<string | null>(null);

    const open = Boolean(update && update.updateAvailable && update.latestVersion);

    useEffect(() => {
        if (!open) {
            setInstalling(false);
            setProgress(null);
            setErrorText(null);
            return;
        }
        const unlisten = subscribeTauriEvent<UpdateProgressEvent>('avi://update-progress', (ev) => {
            setProgress(ev.payload);
        });
        const onKeyDown = (ev: KeyboardEvent) => {
            if (ev.key === 'Escape' && !installing) {
                ev.preventDefault();
                ev.stopPropagation();
                onClose();
            }
        };
        window.addEventListener('keydown', onKeyDown, true);
        return () => {
            unlisten();
            window.removeEventListener('keydown', onKeyDown, true);
        };
    }, [installing, onClose, open]);

    const handleInstall = async () => {
        if (installing) return;
        setInstalling(true);
        setErrorText(null);
        try {
            const msg = await aviApi.installAppUpdate();
            onInstalled?.(msg);
            onClose();
        } catch (err) {
            setErrorText(err instanceof Error ? err.message : String(err));
        } finally {
            setInstalling(false);
        }
    };

    const latestVersion = update?.latestVersion ?? '';

    return (
        <AnimatePresence>
            {open && update && (
                <motion.div
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0 }}
                    transition={{ duration: 0.14 }}
                    className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/35 backdrop-blur-[4px]"
                    onClick={() => {
                        if (!installing) onClose();
                    }}
                >
                    <motion.div
                        role="alertdialog"
                        aria-modal="true"
                        aria-labelledby="avi-update-title"
                        initial={{ opacity: 0, scale: 0.96, y: 6 }}
                        animate={{ opacity: 1, scale: 1, y: 0 }}
                        exit={{ opacity: 0, scale: 0.96, y: 6 }}
                        transition={{ type: 'spring', stiffness: 440, damping: 34 }}
                        onClick={(e) => e.stopPropagation()}
                        className="avi-popover w-full max-w-[380px] rounded-[14px] p-4 flex flex-col gap-3.5"
                    >
                        <div className="flex items-start gap-2.5">
                            <div className="shrink-0 mt-0.5">
                                <AviOrb
                                    state={installing ? 'executing' : 'completed'}
                                    size={20}
                                    accentColor={accentColor}
                                />
                            </div>
                            <div className="min-w-0 flex-1">
                                <div className="flex items-center gap-2 flex-wrap">
                                    <h2
                                        id="avi-update-title"
                                        className="text-[13.5px] font-semibold tracking-tight text-[var(--avi-text)]"
                                    >
                                        Update available
                                    </h2>
                                    <Badge variant="pixel" className="px-1.5 py-0.5 text-[10px]">
                                        v{update.currentVersion} -&gt; v{latestVersion}
                                    </Badge>
                                </div>
                                <p className="text-[12px] text-[var(--avi-text-secondary)] mt-1 leading-relaxed">
                                    A newer release of avi. is ready for {update.platform} (
                                    {update.arch}).
                                </p>
                            </div>
                        </div>

                        {update.releaseNotes && (
                            <div className="rounded-[8px] border border-[var(--avi-border)] bg-[var(--avi-surface-muted)] px-3 py-2 max-h-32 overflow-y-auto avi-scroll text-[11.5px] leading-relaxed text-[var(--avi-text-secondary)] whitespace-pre-wrap">
                                {update.releaseNotes}
                            </div>
                        )}

                        {progress && (
                            <div className="flex flex-col gap-1.5">
                                <div className="flex items-center justify-between text-[11px] text-[var(--avi-text-secondary)]">
                                    <span className="truncate">{progress.message}</span>
                                    <span className="font-mono tabular-nums shrink-0">
                                        {progress.percent}%
                                    </span>
                                </div>
                                <div className="h-1.5 rounded-full bg-[var(--avi-surface-muted)] overflow-hidden">
                                    <div
                                        className="h-full rounded-full bg-[var(--avi-accent)] transition-all duration-150"
                                        style={{ width: `${progress.percent}%` }}
                                    />
                                </div>
                            </div>
                        )}

                        {errorText && (
                            <div className="rounded-[8px] px-2.5 py-1.5 text-[11.5px] bg-[var(--avi-danger-soft)] text-[var(--avi-danger)]">
                                {errorText}
                            </div>
                        )}

                        <div className="flex items-center justify-between gap-2 pt-1">
                            {onSkipVersion && latestVersion ? (
                                <Button
                                    variant="ghost"
                                    size="sm"
                                    disabled={installing}
                                    onClick={() => {
                                        onSkipVersion(latestVersion);
                                        onClose();
                                    }}
                                >
                                    Skip v{latestVersion}
                                </Button>
                            ) : (
                                <span />
                            )}

                            <div className="flex items-center gap-1.5">
                                <Button
                                    variant="ghost"
                                    size="sm"
                                    disabled={installing}
                                    onClick={onClose}
                                >
                                    Later
                                </Button>
                                <Button
                                    variant="primary"
                                    size="sm"
                                    disabled={installing}
                                    icon={<Download className="w-3.5 h-3.5" />}
                                    onClick={() => void handleInstall()}
                                >
                                    {installing
                                        ? 'Installing...'
                                        : update.assetUrl
                                          ? 'Update now'
                                          : 'Open release'}
                                </Button>
                            </div>
                        </div>
                    </motion.div>
                </motion.div>
            )}
        </AnimatePresence>
    );
};
