import { useEffect } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { AviOrb } from '@/ui/components/avi-orb';
import { Button } from './button';

interface AlertDialogProps {
    open: boolean;
    title: string;
    description: string;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
    busy?: boolean;
    accentColor?: string;
    onConfirm: () => void;
    onCancel: () => void;
}

export const AlertDialog = ({
    open,
    title,
    description,
    confirmLabel = 'Confirm',
    cancelLabel = 'Cancel',
    danger = false,
    busy = false,
    accentColor,
    onConfirm,
    onCancel,
}: AlertDialogProps) => {
    useEffect(() => {
        if (!open) return;
        const onKeyDown = (ev: KeyboardEvent) => {
            if (ev.key === 'Escape') {
                ev.preventDefault();
                ev.stopPropagation();
                if (!busy) onCancel();
            }
        };
        window.addEventListener('keydown', onKeyDown, true);
        return () => window.removeEventListener('keydown', onKeyDown, true);
    }, [busy, onCancel, open]);

    return (
        <AnimatePresence>
            {open && (
                <motion.div
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                    exit={{ opacity: 0 }}
                    transition={{ duration: 0.14 }}
                    className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/35 backdrop-blur-[4px]"
                    onClick={() => {
                        if (!busy) onCancel();
                    }}
                >
                    <motion.div
                        role="alertdialog"
                        aria-modal="true"
                        aria-labelledby="avi-alert-title"
                        aria-describedby="avi-alert-desc"
                        initial={{ opacity: 0, scale: 0.96, y: 6 }}
                        animate={{ opacity: 1, scale: 1, y: 0 }}
                        exit={{ opacity: 0, scale: 0.96, y: 6 }}
                        transition={{ type: 'spring', stiffness: 440, damping: 34 }}
                        onClick={(e) => e.stopPropagation()}
                        className="avi-popover w-full max-w-[336px] rounded-[14px] p-4 flex flex-col gap-3.5"
                    >
                        <div className="flex items-start gap-2.5">
                            <div className="shrink-0 mt-0.5">
                                <AviOrb
                                    state={danger ? 'awaiting_approval' : 'idle'}
                                    size={18}
                                    accentColor={accentColor}
                                />
                            </div>
                            <div className="min-w-0 flex-1">
                                <h2
                                    id="avi-alert-title"
                                    className="text-[13.5px] font-semibold tracking-tight text-[var(--avi-text)]"
                                >
                                    {title}
                                </h2>
                                <p
                                    id="avi-alert-desc"
                                    className="text-[12px] text-[var(--avi-text-secondary)] mt-1 leading-relaxed break-words"
                                >
                                    {description}
                                </p>
                            </div>
                        </div>

                        <div className="flex items-center justify-end gap-1.5 pt-1">
                            <Button
                                variant="ghost"
                                size="sm"
                                disabled={busy}
                                onClick={onCancel}
                                className="rounded-[7px]"
                            >
                                {cancelLabel}
                            </Button>
                            <Button
                                variant={danger ? 'danger' : 'primary'}
                                size="sm"
                                disabled={busy}
                                onClick={onConfirm}
                                className="rounded-[7px]"
                            >
                                {confirmLabel}
                            </Button>
                        </div>
                    </motion.div>
                </motion.div>
            )}
        </AnimatePresence>
    );
};
