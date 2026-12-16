import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { AnimatePresence, motion } from 'motion/react';
import type { AppStateKind } from '@/api/types';
import { aviApi } from '@/api/client';
import { DEFAULT_ACCENT_COLOR, getStatePalette, hexToRgba } from '@/shared/accent';
import { AviOrb } from './avi-orb';

interface MorphOrbSlotProps {
    state: AppStateKind;
    size: number;
    accentColor?: string;
    seasonal?: boolean;
    onClick?: () => void;
}

export const MorphOrbSlot = ({
    state,
    size,
    accentColor,
    seasonal = false,
    onClick,
}: MorphOrbSlotProps) => {
    const slotRef = useRef<HTMLDivElement | null>(null);
    const mergedRef = useRef(false);
    const [merged, setMerged] = useState(false);
    const [rippleKey, setRippleKey] = useState(0);

    const releaseDock = useCallback(() => {
        if (!mergedRef.current) return;
        mergedRef.current = false;
        setMerged(false);
        setRippleKey((k) => k + 1);
        void aviApi.undockOrb().catch(() => {});
    }, []);

    useEffect(() => {
        const onBlurOrHide = () => releaseDock();
        window.addEventListener('blur', onBlurOrHide);
        document.addEventListener('visibilitychange', onBlurOrHide);
        return () => {
            window.removeEventListener('blur', onBlurOrHide);
            document.removeEventListener('visibilitychange', onBlurOrHide);
            releaseDock();
        };
    }, [releaseDock]);

    const handlePointerEnter = async () => {
        const el = slotRef.current;
        if (!el) return;
        mergedRef.current = true;
        setMerged(true);
        setRippleKey((k) => k + 1);

        const rect = el.getBoundingClientRect();
        let gx = window.screenX + rect.left + rect.width / 2;
        let gy = window.screenY + rect.top + rect.height / 2;
        try {
            const win = getCurrentWindow();
            const [pos, dpr] = await Promise.all([win.innerPosition(), win.scaleFactor()]);
            if (dpr > 0) {
                gx = pos.x / dpr + rect.left + rect.width / 2;
                gy = pos.y / dpr + rect.top + rect.height / 2;
            }
        } catch {
            gx = window.screenX + rect.left + rect.width / 2;
        }

        if (mergedRef.current) {
            void aviApi.dockOrb(gx, gy).catch(() => {});
        }
    };

    const palette = getStatePalette(state, accentColor || DEFAULT_ACCENT_COLOR);

    return (
        <div
            ref={slotRef}
            onPointerEnter={() => void handlePointerEnter()}
            onPointerLeave={releaseDock}
            className="relative inline-flex items-center justify-center"
        >
            <AnimatePresence>
                {rippleKey > 0 && (
                    <motion.span
                        key={rippleKey}
                        initial={
                            merged ? { scale: 1.55, opacity: 0.72 } : { scale: 0.72, opacity: 0.65 }
                        }
                        animate={merged ? { scale: 0.78, opacity: 0 } : { scale: 1.55, opacity: 0 }}
                        transition={{ duration: 0.34, ease: [0.22, 1, 0.36, 1] }}
                        className="absolute rounded-[10px] pointer-events-none"
                        style={{
                            width: size * 1.18,
                            height: size * 1.18,
                            border: `1.5px solid ${hexToRgba(palette.core, 0.85)}`,
                            boxShadow: `0 0 14px ${hexToRgba(palette.secondary, 0.35)}`,
                        }}
                    />
                )}
            </AnimatePresence>

            <motion.div
                animate={merged ? { scale: 1.12 } : { scale: 1 }}
                transition={{ type: 'spring', stiffness: 480, damping: 16, mass: 0.72 }}
                className="inline-flex items-center justify-center"
            >
                <AviOrb
                    state={state}
                    size={size}
                    accentColor={accentColor}
                    seasonal={seasonal}
                    onClick={onClick}
                />
            </motion.div>
        </div>
    );
};
