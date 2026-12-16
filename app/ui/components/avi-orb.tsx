import { useEffect, useRef } from 'react';
import { getStatePalette, mixHex, readCachedAccent } from '@/shared/accent';
import { getPixelAccessoryForDate } from '@/shared/seasonal-accessories';
import type { AppStateKind } from '@/api/types';

interface AviOrbProps {
    state: AppStateKind;
    size?: number;
    scale?: number;
    label?: string | null;
    showLabel?: boolean;
    accentColor?: string;
    seasonal?: boolean;
    vx?: number;
    vy?: number;
    hovered?: boolean;
    interactive?: boolean;
    onClick?: () => void;
}

const BAYER_4X4 = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map((v) => (v + 0.5) / 16);

const GLYPH_WORK = ['.#.##.', '..###.', '.####.', '##..#.', '#.....', '......'];
const GLYPH_LISTEN = ['..##..', '.####.', '######', '.####.', '..##..', '......'];
const GLYPH_ASK = ['.###.', '#...#', '...#.', '..#..', '.....', '..#..'];
const GLYPH_ERR = ['#...#', '.#.#.', '..#..', '.#.#.', '#...#'];
const GLYPH_Z = ['####', '..#.', '.#..', '####'];
const GLYPH_SPARK = ['..#..', '.###.', '..#..'];

const clamp = (v: number, min: number, max: number): number => (v < min ? min : v > max ? max : v);

const smoothstep = (t: number): number => {
    const x = clamp(t, 0, 1);
    return x * x * (3 - 2 * x);
};

const drawGlyph = (
    ctx: CanvasRenderingContext2D,
    rows: string[],
    ox: number,
    oy: number,
    px: number,
    color: string
): void => {
    ctx.fillStyle = color;
    rows.forEach((row, r) => {
        for (let c = 0; c < row.length; c += 1) {
            if (row[c] === '#') {
                ctx.fillRect(Math.round(ox + c * px), Math.round(oy + r * px), px, px);
            }
        }
    });
};

export const AviOrb = ({
    state,
    size = 42,
    scale = 1,
    label = null,
    showLabel = false,
    accentColor,
    seasonal = false,
    vx,
    vy,
    hovered = false,
    interactive,
    onClick,
}: AviOrbProps) => {
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const externalDriven = typeof vx === 'number' || typeof vy === 'number';
    const orbPx = Math.max(16, Math.round(size * scale));
    const boxPx = seasonal
        ? Math.round(orbPx * 1.72)
        : orbPx <= 24
          ? Math.round(orbPx * 1.24)
          : Math.round(orbPx * 1.48);
    const isInteractive = interactive ?? (!externalDriven && orbPx >= 28);

    const velocityRef = useRef<{ vx: number; vy: number; at: number }>({
        vx: 0,
        vy: 0,
        at: 0,
    });
    const externalHoveredRef = useRef<boolean>(hovered);
    externalHoveredRef.current = hovered;
    const localHoverRef = useRef<{ over: boolean; rx: number; ry: number }>({
        over: false,
        rx: 0,
        ry: 0,
    });
    const pokeRef = useRef<{ timer: number; combo: number; lastAt: number }>({
        timer: 0,
        combo: 0,
        lastAt: 0,
    });

    if (externalDriven) {
        velocityRef.current = {
            vx: vx ?? 0,
            vy: vy ?? 0,
            at: performance.now(),
        };
    }

    useEffect(() => {
        if (externalDriven) return;

        let lastX: number | null = null;
        let lastY: number | null = null;
        let lastAt = performance.now();

        const onPointerMove = (ev: PointerEvent) => {
            const now = performance.now();
            const dt = Math.max(0.012, (now - lastAt) / 1000);
            let mvx = 0;
            let mvy = 0;
            if (lastX !== null && lastY !== null && now - lastAt < 250) {
                mvx = (ev.clientX - lastX) / dt;
                mvy = (ev.clientY - lastY) / dt;
            }

            const rect = canvasRef.current?.getBoundingClientRect();
            if (rect && rect.width > 0) {
                const dx = ev.clientX - (rect.left + rect.width / 2);
                const dy = ev.clientY - (rect.top + rect.height / 2);
                const dist = Math.hypot(dx, dy);
                if (dist > 4) {
                    const aimWeight = clamp(dist / 200, 0.25, 1) * 165;
                    mvx = mvx * 0.72 + (dx / dist) * aimWeight;
                    mvy = mvy * 0.72 + (dy / dist) * aimWeight;
                }
                if (localHoverRef.current.over) {
                    const halfW = Math.max(12, rect.width / 2);
                    localHoverRef.current.rx = clamp(dx / halfW, -1, 1);
                    localHoverRef.current.ry = clamp(dy / halfW, -1, 1);
                }
            }

            velocityRef.current = { vx: mvx, vy: mvy, at: now };
            lastX = ev.clientX;
            lastY = ev.clientY;
            lastAt = now;
        };

        window.addEventListener('pointermove', onPointerMove, { passive: true });
        return () => {
            window.removeEventListener('pointermove', onPointerMove);
        };
    }, [externalDriven]);

    const resolvedAccent = accentColor ?? readCachedAccent();

    useEffect(() => {
        const canvas = canvasRef.current;
        if (!canvas) return;
        const ctx = canvas.getContext('2d');
        if (!ctx) return;

        const palette = getStatePalette(state, resolvedAccent);
        const inkDark = mixHex(palette.secondary, '#06080D', 0.86);
        const ramp = [
            inkDark,
            mixHex(palette.secondary, '#080C14', 0.42),
            palette.secondary,
            palette.core,
            '#FFFFFF',
        ];

        const dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
        const pixelSize = boxPx * dpr;
        canvas.width = pixelSize;
        canvas.height = pixelSize;

        const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        const cell =
            orbPx <= 24 ? Math.max(2, Math.round(1.8 * dpr)) : Math.max(3, Math.round(2.3 * dpr));
        const dot = Math.max(1, cell - Math.max(1, Math.round(0.6 * dpr)));
        const showEyes = orbPx >= 20;
        const expressiveIdle = orbPx >= 28;

        let rafId = 0;
        const start = performance.now();
        let prevFrame = start;
        let smoothVx = 0;
        let smoothVy = 0;
        let gazeX = 0;
        let gazeY = 0;
        let hoverAmt = 0;
        let facingSide = 1;
        let turnTimer = 0;

        const renderFrame = (nowMs: number) => {
            const dt = clamp((nowMs - prevFrame) / 1000, 0.004, 0.05);
            prevFrame = nowMs;
            const t = reduced ? 0 : (nowMs - start) / 1000;

            const rawVel = velocityRef.current;
            const stale = !externalDriven && nowMs - rawVel.at > 950;
            const targetVx = stale ? 0 : rawVel.vx;
            const targetVy = stale ? 0 : rawVel.vy;

            const velBlend = 1 - Math.exp(-12 * dt);
            smoothVx += (targetVx - smoothVx) * velBlend;
            smoothVy += (targetVy - smoothVy) * velBlend;

            const hoverTarget =
                (externalHoveredRef.current || localHoverRef.current.over) && !reduced ? 1 : 0;
            hoverAmt += (hoverTarget - hoverAmt) * (1 - Math.exp(-14 * dt));

            const speed = Math.hypot(smoothVx, smoothVy);
            const hasPointerMotion = !reduced && speed > 18;
            const pointerX = localHoverRef.current.over
                ? localHoverRef.current.rx
                : clamp(smoothVx / 240, -1, 1);
            const pointerY = localHoverRef.current.over
                ? localHoverRef.current.ry
                : clamp(smoothVy / 240, -0.78, 0.78);

            ctx.setTransform(1, 0, 0, 1, 0, 0);
            ctx.clearRect(0, 0, pixelSize, pixelSize);

            let cx = pixelSize / 2;
            let cy = seasonal ? pixelSize / 2 + cell * 1.6 : pixelSize / 2;
            let sx = 1;
            let sy = 1;
            const baseR = orbPx * dpr * 0.42;
            let radius = baseR * (1 + hoverAmt * 0.085);
            let baseLookX = 0;
            let baseLookY = 0;
            let blinkOpen = t % 3.6 < 0.12 ? 0 : 1;
            let idleSpark = hoverAmt > 0.35 ? hoverAmt * 0.85 : 0;
            let idleWave: number | null = hoverAmt > 0.25 ? t : null;
            let idleSnooze = 0;

            if (state === 'idle') {
                const flyTilt = clamp(speed / 900, 0, 0.22);
                if (hoverAmt > 0.2 && !reduced) {
                    const excite = Math.sin(t * 7.2);
                    cy += excite * 0.85 * hoverAmt * dpr;
                    sy = 1 + excite * 0.04 * hoverAmt;
                    sx = 2 - sy;
                    blinkOpen = 1;
                } else if (speed > 25 && !reduced) {
                    const breath = Math.sin(t * 2.4);
                    cy += breath * 0.6 * dpr;
                    sx = 1 + flyTilt * 0.55;
                    sy = 1 - flyTilt * 0.32;
                } else if (!expressiveIdle) {
                    const breath = Math.sin(t * 2.1);
                    cy += breath * 0.8 * dpr;
                    sy = 1 + breath * 0.03;
                    sx = 2 - sy;
                    const glanceCycle = t % 7.5;
                    if (glanceCycle > 2 && glanceCycle < 3.4) {
                        baseLookX = Math.sin(((glanceCycle - 2) / 1.4) * Math.PI) * 0.55;
                    }
                } else {
                    const phase = t % 16;
                    if (phase < 2.2) {
                        const u = phase / 2.2;
                        const breath = Math.sin(t * 2.1);
                        cy += breath * 0.9 * dpr;
                        sy = 1 + breath * 0.03;
                        sx = 2 - sy;
                        baseLookX = Math.sin(u * Math.PI * 2) * 0.65;
                        baseLookY = -0.1 * Math.sin(u * Math.PI);
                    } else if (phase < 4.4) {
                        const p = phase - 2.2;
                        if (p < 0.35) {
                            const c = smoothstep(p / 0.35);
                            sy = 1 - 0.14 * c;
                            sx = 1 + 0.14 * c;
                            cy += 1.6 * dpr * c;
                        } else if (p < 1.15) {
                            const arc = Math.sin(((p - 0.35) / 0.8) * Math.PI);
                            cy -= arc * 5.2 * dpr;
                            sy = 1 + 0.11 * arc;
                            sx = 1 - 0.08 * arc;
                            blinkOpen = 0.65;
                            idleSpark = arc;
                        } else if (p < 1.45) {
                            const land = Math.sin(((p - 1.15) / 0.3) * Math.PI);
                            sy = 1 - 0.12 * land;
                            sx = 1 + 0.12 * land;
                            cy += 1.4 * dpr * land;
                        } else {
                            const breath = Math.sin(t * 2.1);
                            cy += breath * 0.8 * dpr;
                        }
                    } else if (phase < 7.0) {
                        const p = phase - 4.4;
                        const breath = Math.sin(t * 2.1);
                        cy += breath * 0.9 * dpr;
                        sy = 1 + breath * 0.03;
                        sx = 2 - sy;
                        baseLookX = p < 1.1 ? -0.75 : p < 2.1 ? 0.75 : 0;
                        baseLookY = p < 2.1 ? -0.35 : 0;
                        if ((p > 2.1 && p < 2.22) || (p > 2.34 && p < 2.46)) {
                            blinkOpen = 0;
                        }
                    } else if (phase < 9.5) {
                        const p = phase - 7.0;
                        const sway = Math.sin(p * Math.PI * 2.4);
                        cx += sway * 1.4 * dpr;
                        cy += Math.abs(Math.sin(p * Math.PI * 2.4)) * -1.4 * dpr;
                        sy = 1 + Math.sin(p * Math.PI * 4.8) * 0.045;
                        sx = 2 - sy;
                        baseLookX = 0.25 * Math.sin(p * 3);
                        idleWave = p;
                    } else if (phase < 11.8) {
                        const stretch = Math.sin(((phase - 9.5) / 2.3) * Math.PI);
                        sy = 1 + 0.11 * stretch;
                        sx = 1 - 0.08 * stretch;
                        cy -= 1.2 * dpr * stretch;
                        baseLookY = -0.35 * stretch;
                    } else {
                        const snoozeT = phase - 11.8;
                        const breath = Math.sin(snoozeT * 1.9);
                        cy += (1.2 + breath * 1.0) * dpr;
                        sy = 0.96 + breath * 0.035;
                        sx = 1.04 - breath * 0.025;
                        if (snoozeT < 2.8) {
                            blinkOpen = 0;
                            idleSnooze = snoozeT;
                        } else if (
                            (snoozeT > 2.85 && snoozeT < 2.97) ||
                            (snoozeT > 3.1 && snoozeT < 3.22)
                        ) {
                            blinkOpen = 0;
                        }
                    }
                }
            } else if (state === 'listening') {
                const wave = Math.abs(Math.sin(t * 4.4));
                radius = baseR * (0.98 + wave * 0.1 + hoverAmt * 0.06);
                sy = 1 + Math.sin(t * 6.5) * 0.05;
                sx = 2 - sy;
                blinkOpen = 1;
            } else if (state === 'thinking') {
                cy += Math.sin(t * 3.1) * 1.1 * dpr;
                baseLookX = Math.sin(t * 2.3) * 0.65;
                baseLookY = -0.22;
            } else if (state === 'executing') {
                const hop = Math.abs(Math.sin(t * 5.2));
                cy -= hop * 1.4 * dpr;
                sx = 1 + hop * 0.06;
                sy = 1 - hop * 0.04;
                baseLookX = Math.sin(t * 3.8) * 0.35;
            } else if (state === 'awaiting_approval') {
                const pulse = Math.sin(t * 3.8);
                sx = 1 + pulse * 0.05;
                sy = 1 - pulse * 0.04;
                baseLookY = -0.26;
            } else if (state === 'completed') {
                const bounce = Math.sin(t * 4.6) * 0.5 + 0.5;
                cy -= bounce * 2.2 * dpr;
                sy = 0.96 + bounce * 0.08;
                sx = 2 - sy;
                blinkOpen = 0.6;
            } else if (state === 'error') {
                cx += Math.sin(t * 38) * 1.3 * dpr;
                baseLookX = Math.sin(t * 16) * 0.4;
            }

            if (pokeRef.current.timer > 0 && !reduced) {
                const duration = 0.56;
                pokeRef.current.timer = Math.max(0, pokeRef.current.timer - dt);
                const u = 1 - pokeRef.current.timer / duration;
                if (u < 0.2) {
                    const c = smoothstep(u / 0.2);
                    sy *= 1 - 0.2 * c;
                    sx *= 1 + 0.18 * c;
                    cy += 2.2 * dpr * c;
                } else if (u < 0.72) {
                    const arc = Math.sin(((u - 0.2) / 0.52) * Math.PI);
                    cy -= arc * (6.2 + Math.min(3, pokeRef.current.combo)) * dpr;
                    sy *= 1 + 0.14 * arc;
                    sx *= 1 - 0.1 * arc;
                    blinkOpen = 0.55;
                    idleSpark = Math.max(idleSpark, arc);
                    if (pokeRef.current.combo >= 2) {
                        baseLookX = Math.sin(u * Math.PI * 4) * 0.9;
                    }
                } else {
                    const land = Math.sin(((u - 0.72) / 0.28) * Math.PI);
                    sy *= 1 - 0.14 * land;
                    sx *= 1 + 0.12 * land;
                    cy += 1.6 * dpr * land;
                }
            }

            const activeFocus = localHoverRef.current.over || hoverAmt > 0.25;
            const pointerBlend = activeFocus
                ? Math.max(0.88, hoverAmt)
                : hasPointerMotion
                  ? clamp(speed / 120, 0.45, 1)
                  : 0;
            const targetLookX = clamp(
                baseLookX * (1 - pointerBlend * 0.78) + pointerX * pointerBlend,
                -1,
                1
            );
            const targetLookY = clamp(
                baseLookY * (1 - pointerBlend * 0.78) + pointerY * pointerBlend,
                -0.8,
                0.8
            );

            const gazeFollow = 1 - Math.exp(-16 * dt);
            gazeX += (targetLookX - gazeX) * gazeFollow;
            gazeY += (targetLookY - gazeY) * gazeFollow;

            if (Math.abs(gazeX) > 0.24) {
                const nextSide = gazeX > 0 ? 1 : -1;
                if (nextSide !== facingSide) {
                    facingSide = nextSide;
                    turnTimer = 0.14;
                }
            }
            if (turnTimer > 0) {
                turnTimer = Math.max(0, turnTimer - dt);
                const flipEnv = Math.sin((turnTimer / 0.14) * Math.PI);
                sx *= 1 - 0.16 * flipEnv;
                sy *= 1 + 0.07 * flipEnv;
                if (turnTimer > 0.03 && turnTimer < 0.11) {
                    blinkOpen = Math.min(blinkOpen, 0.35);
                }
            }

            const reach = radius * Math.max(sx, sy) + cell;
            const gyMin = Math.floor((cy - reach) / cell);
            const gyMax = Math.ceil((cy + reach) / cell);
            const gxMin = Math.floor((cx - reach) / cell);
            const gxMax = Math.ceil((cx + reach) / cell);

            for (let gy = gyMin; gy <= gyMax; gy += 1) {
                for (let gx = gxMin; gx <= gxMax; gx += 1) {
                    const px = gx * cell + cell / 2 - cx;
                    const py = gy * cell + cell / 2 - cy;
                    const ux = px / (radius * sx);
                    const uy = py / (radius * sy);
                    const d = ux * ux + uy * uy;
                    if (d > 1) continue;

                    const lit = clamp(
                        0.14 +
                            hoverAmt * 0.09 +
                            0.48 * Math.sqrt(1 - d) -
                            0.22 * ux -
                            0.28 * uy +
                            (d > 0.78 ? -0.2 : 0),
                        0,
                        1
                    );
                    const thresh = BAYER_4X4[((gy & 3) << 2) + (gx & 3)] ?? 0.5;
                    const level = clamp(Math.floor(lit * 3.999 + thresh - 0.5), 0, 3) + 1;
                    ctx.fillStyle = ramp[level] ?? palette.secondary;
                    ctx.fillRect(gx * cell, gy * cell, dot, dot);
                }
            }

            if (showEyes) {
                const turnSq = turnTimer > 0 ? 0.65 : 1;
                const eyeH =
                    blinkOpen === 0
                        ? 1
                        : state === 'completed' || blinkOpen < 0.8 || turnSq < 0.8
                          ? 1
                          : 2;
                const turnAngle = gazeX * 0.52;
                const cosTurn = Math.cos(turnAngle);
                const shiftPx = Math.sin(turnAngle) * radius * 0.44 * sx + gazeX * cell * 0.75;
                const spread = orbPx <= 24 ? 0.32 : 0.34;
                const eyeOrder = gazeX >= 0 ? [-1, 1] : [1, -1];

                for (const side of eyeOrder) {
                    const sideDist = side * radius * spread * sx * cosTurn;
                    const ex = Math.round((cx + sideDist + shiftPx) / cell) * cell;
                    const ey =
                        Math.round((cy - radius * 0.1 * sy + gazeY * cell * 1.15) / cell) * cell;

                    if (orbPx >= 28) {
                        ctx.fillStyle = ramp[3] ?? palette.core;
                        for (let j = -1; j <= 1; j += 1) {
                            for (let i = -1; i <= 1; i += 1) {
                                ctx.fillRect(ex + i * cell, ey + j * cell, dot, dot);
                            }
                        }
                    }

                    ctx.fillStyle = ramp[0] ?? '#06080D';
                    ctx.fillRect(ex, ey + (eyeH === 1 ? cell * 0.45 : 0), dot, eyeH * cell - 1);
                }
            }

            if (seasonal && orbPx >= 36) {
                const accessory = getPixelAccessoryForDate(new Date(), palette.secondary);
                const rows = accessory.rows;
                const cols = rows[0]?.length ?? 0;
                if (cols > 0) {
                    const swayX = !reduced
                        ? Math.sin(t * 2.6) * (0.35 + hoverAmt * 0.85) * cell
                        : 0;
                    const originX =
                        Math.round((cx + gazeX * cell * 0.7 - (cols * cell) / 2) / cell) * cell;
                    const crownY = cy - radius * sy;
                    const originY =
                        accessory.anchor === 'eyes'
                            ? Math.round(
                                  (cy - radius * 0.14 * sy + gazeY * cell * 1.15 - cell) / cell
                              ) * cell
                            : Math.round((crownY - (rows.length - 1.5) * cell) / cell) * cell;

                    for (let r = 0; r < rows.length; r += 1) {
                        const row = rows[r];
                        if (!row) continue;
                        const tipFactor =
                            accessory.anchor === 'hat'
                                ? Math.max(0, 1 - r / Math.max(1, rows.length - 2))
                                : 0;
                        const dxRow = Math.round((swayX * tipFactor) / cell) * cell;
                        for (let c = 0; c < row.length; c += 1) {
                            const ch = row[c];
                            if (!ch || ch === '.') continue;
                            const fill = accessory.palette[ch];
                            if (!fill) continue;
                            ctx.fillStyle = fill;
                            ctx.fillRect(originX + dxRow + c * cell, originY + r * cell, dot, dot);
                        }
                    }
                }
            }

            if (idleWave !== null && expressiveIdle && !reduced) {
                const waveY = Math.sin(idleWave * 14) * cell * 0.9;
                const hx = Math.round((cx + radius * sx + cell * 1.4) / cell) * cell;
                const hy = Math.round((cy - cell * 0.8 + waveY) / cell) * cell;
                ctx.fillStyle = ramp[4] ?? '#FFFFFF';
                ctx.fillRect(hx, hy, dot, dot);
                ctx.fillStyle = ramp[3] ?? palette.core;
                ctx.fillRect(hx - cell, hy + cell, dot, dot);
                ctx.fillRect(hx, hy + cell, dot, dot);
            }

            if (idleSpark > 0.35 && expressiveIdle && !reduced) {
                const gPx = Math.max(1, Math.round(1.1 * dpr));
                drawGlyph(
                    ctx,
                    GLYPH_SPARK,
                    cx - radius * 0.9,
                    cy - radius - 4 * gPx,
                    gPx,
                    ramp[4] ?? '#FFFFFF'
                );
            }

            if (idleSnooze > 0.25 && expressiveIdle && !reduced) {
                const gPx = Math.max(1, Math.round(1 * dpr));
                const floatU = (idleSnooze % 1.4) / 1.4;
                ctx.save();
                ctx.globalAlpha = Math.sin(floatU * Math.PI);
                drawGlyph(
                    ctx,
                    GLYPH_Z,
                    cx + radius * 0.58 + floatU * 4 * gPx,
                    cy - radius * 0.85 - floatU * 7 * gPx,
                    gPx,
                    palette.core
                );
                ctx.restore();
            }

            if (state === 'thinking' || state === 'executing') {
                const arcRadius = radius + cell * 1.4;
                const speedRot = state === 'executing' ? 5.2 : 3.2;
                for (let i = 0; i < 6; i += 1) {
                    const a = t * speedRot - i * 0.19;
                    const ox = Math.round((cx + Math.cos(a) * arcRadius) / cell) * cell;
                    const oy = Math.round((cy + Math.sin(a) * arcRadius * 0.94) / cell) * cell;
                    ctx.fillStyle = i < 2 ? (ramp[4] ?? '#FFFFFF') : (ramp[3] ?? palette.core);
                    ctx.fillRect(ox, oy, dot, dot);
                }
            }

            if (state === 'listening' && !reduced) {
                const waveProgress = (t * 0.95) % 1;
                const waveR = radius + cell * (0.8 + waveProgress * 2.4);
                ctx.save();
                ctx.globalAlpha = 1 - waveProgress;
                for (let i = 0; i < 16; i += 1) {
                    const a = (i / 16) * Math.PI * 2;
                    const ox = Math.round((cx + Math.cos(a) * waveR) / cell) * cell;
                    const oy = Math.round((cy + Math.sin(a) * waveR) / cell) * cell;
                    ctx.fillStyle = ramp[3] ?? palette.core;
                    ctx.fillRect(ox, oy, dot, dot);
                }
                ctx.restore();
            }

            if (orbPx >= 28) {
                const gPx = Math.max(1, Math.round(1.1 * dpr));
                if (state === 'executing') {
                    drawGlyph(ctx, GLYPH_WORK, pixelSize - 7 * gPx, 1 * gPx, gPx, palette.core);
                } else if (state === 'listening') {
                    drawGlyph(ctx, GLYPH_LISTEN, pixelSize - 7 * gPx, 1 * gPx, gPx, palette.core);
                } else if (state === 'awaiting_approval') {
                    drawGlyph(ctx, GLYPH_ASK, pixelSize - 7 * gPx, 1 * gPx, gPx, '#FFD60A');
                } else if (state === 'error') {
                    drawGlyph(ctx, GLYPH_ERR, pixelSize - 7 * gPx, 1 * gPx, gPx, '#FF453A');
                }
            }

            if (!reduced) {
                rafId = window.requestAnimationFrame(renderFrame);
            }
        };

        renderFrame(performance.now());
        return () => {
            if (rafId) window.cancelAnimationFrame(rafId);
        };
    }, [state, resolvedAccent, seasonal, orbPx, boxPx, externalDriven]);

    const palette = getStatePalette(state, resolvedAccent);

    const triggerPoke = () => {
        const now = performance.now();
        const recent = now - pokeRef.current.lastAt < 1400;
        pokeRef.current = {
            timer: 0.56,
            combo: recent ? pokeRef.current.combo + 1 : 0,
            lastAt: now,
        };
        onClick?.();
    };

    return (
        <div
            onPointerEnter={() => {
                if (isInteractive) localHoverRef.current.over = true;
            }}
            onPointerLeave={() => {
                localHoverRef.current.over = false;
            }}
            onClick={() => {
                if (isInteractive) triggerPoke();
            }}
            className={`relative flex flex-col items-center justify-center select-none ${
                isInteractive ? 'pointer-events-auto cursor-pointer' : 'pointer-events-none'
            }`}
        >
            <div
                className="relative flex items-center justify-center"
                style={{ width: boxPx, height: boxPx }}
            >
                <canvas
                    ref={canvasRef}
                    style={{ width: boxPx, height: boxPx, imageRendering: 'pixelated' }}
                    aria-hidden="true"
                />
            </div>

            {showLabel && label && (
                <div className="avi-popover mt-0.5 px-2.5 py-0.5 rounded-full flex items-center gap-1.5 max-w-[136px]">
                    <span
                        className="w-1.5 h-1.5 rounded-[1px] animate-pulse shrink-0"
                        style={{ backgroundColor: palette.secondary }}
                    />
                    <span className="text-[10.5px] font-medium tracking-tight text-[var(--avi-text)] whitespace-nowrap truncate">
                        {label}
                    </span>
                </div>
            )}
        </div>
    );
};
