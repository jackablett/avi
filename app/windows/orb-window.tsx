import { useEffect, useRef, useState } from 'react';
import { motion } from 'motion/react';
import { aviApi } from '@/api/client';
import { subscribeTauriEvent } from '@/shared/tauri-events';
import type { OrbSnapshot } from '@/api/types';
import { AviOrb } from '@/ui/components/avi-orb';
import { useAviSettings } from '@/hooks/use-avi-settings';
import { useTheme } from '@/hooks/use-theme';

const INITIAL_ORB: OrbSnapshot = {
    state: 'idle',
    behavior: 'follow_cursor',
    statusLabel: null,
    visible: false,
    cursorX: 0,
    cursorY: 0,
    orbX: 0,
    orbY: 0,
    targetX: null,
    targetY: null,
    scale: 1,
    docked: false,
};

export const OrbWindow = () => {
    const { settings } = useAviSettings();
    const [orb, setOrb] = useState<OrbSnapshot>(INITIAL_ORB);
    const [velocity, setVelocity] = useState<{ vx: number; vy: number }>({ vx: 0, vy: 0 });
    const prevRef = useRef<{
        orbX: number;
        orbY: number;
        cursorX: number;
        cursorY: number;
        at: number;
    } | null>(null);

    useTheme(settings?.theme, true, settings?.accentColor);

    useEffect(() => {
        void aviApi
            .getOrbSnapshot()
            .then(setOrb)
            .catch(() => {});

        let decayTimer: number | null = null;
        let rafId: number | null = null;
        let pendingOrb: OrbSnapshot | null = null;

        const flushOrb = () => {
            rafId = null;
            const next = pendingOrb;
            if (!next) return;
            pendingOrb = null;
            const now = performance.now();
            const prev = prevRef.current;
            if (prev) {
                const dt = Math.max(0.012, (now - prev.at) / 1000);
                const orbVx = (next.orbX - prev.orbX) / dt;
                const orbVy = (next.orbY - prev.orbY) / dt;
                const curVx = (next.cursorX - prev.cursorX) / dt;
                const curVy = (next.cursorY - prev.cursorY) / dt;
                setVelocity({
                    vx: orbVx * 0.45 + curVx * 0.55,
                    vy: orbVy * 0.45 + curVy * 0.55,
                });
            }
            prevRef.current = {
                orbX: next.orbX,
                orbY: next.orbY,
                cursorX: next.cursorX,
                cursorY: next.cursorY,
                at: now,
            };
            if (decayTimer !== null) window.clearTimeout(decayTimer);
            decayTimer = window.setTimeout(() => setVelocity({ vx: 0, vy: 0 }), 160);
            setOrb(next);
        };

        const unlisten = subscribeTauriEvent<OrbSnapshot>('avi://orb', (event) => {
            pendingOrb = event.payload;
            if (rafId === null) {
                rafId = window.requestAnimationFrame(flushOrb);
            }
        });

        return () => {
            if (rafId !== null) window.cancelAnimationFrame(rafId);
            if (decayTimer !== null) window.clearTimeout(decayTimer);
            unlisten();
        };
    }, []);

    if (!orb.visible || !settings?.onboardingCompleted) {
        return null;
    }

    const showLabel =
        orb.state !== 'idle' &&
        Boolean(orb.statusLabel) &&
        (orb.behavior !== 'follow_cursor' ||
            orb.state === 'executing' ||
            orb.state === 'awaiting_approval' ||
            orb.state === 'listening' ||
            orb.state === 'completed');

    const cursorOverOrb =
        Math.hypot(orb.cursorX - orb.orbX, orb.cursorY - orb.orbY) < 20 * orb.scale;

    return (
        <div className="w-screen h-screen flex items-center justify-center pointer-events-none bg-transparent">
            <motion.div
                initial={{ scale: 0.35, opacity: 0 }}
                animate={orb.docked ? { scale: 0.14, opacity: 0 } : { scale: 1, opacity: 1 }}
                transition={
                    orb.docked
                        ? { duration: 0.13, ease: [0.32, 0, 0.67, 0] }
                        : { type: 'spring', stiffness: 560, damping: 18, mass: 0.68 }
                }
                onClick={() => {
                    if (!orb.docked) {
                        void aviApi.toggleQuickChat();
                    }
                }}
                className="flex items-center justify-center pointer-events-auto cursor-pointer"
            >
                <AviOrb
                    state={orb.state}
                    size={40}
                    scale={orb.scale}
                    label={orb.statusLabel}
                    showLabel={showLabel}
                    accentColor={settings?.accentColor}
                    vx={velocity.vx}
                    vy={velocity.vy}
                    hovered={cursorOverOrb}
                />
            </motion.div>
        </div>
    );
};
