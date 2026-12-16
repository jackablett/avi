import { useEffect, useMemo, useRef, useState, type PointerEvent } from 'react';
import { AnimatePresence } from 'motion/react';
import { subscribeTauriEvent } from '@/shared/tauri-events';
import { getStatePalette, hexToRgba, readCachedAccent } from '@/shared/accent';
import { aviApi } from '@/api/client';
import type {
    AnnotationKind,
    AppStateKind,
    CanvasAnnotation,
    CanvasSnapshot,
    HitRect,
    OrbSnapshot,
    Point2D,
} from '@/api/types';
import { GenerativeCardView } from '@/ui/components/generative-card';
import { CanvasAnnotationLayer } from '@/ui/canvas/canvas-annotations';
import { DrawToolbar, type DrawTool } from '@/ui/canvas/draw-toolbar';
import {
    buildSmoothPath,
    buildTaperedTrailPath,
    prepareTrailPoints,
} from '@/ui/canvas/trail-geometry';
import { useAviSettings } from '@/hooks/use-avi-settings';
import { useTheme } from '@/hooks/use-theme';

const EXTRA_SWATCHES = ['#30D158', '#FF9F0A', '#FF453A'];

export const CanvasWindow = () => {
    const { settings } = useAviSettings();
    const aviAccent = settings?.accentColor || readCachedAccent();
    const [snapshot, setSnapshot] = useState<CanvasSnapshot>({
        interactive: false,
        displayX: 0,
        displayY: 0,
        displayWidth: 1440,
        displayHeight: 900,
        safeTop: 0,
        safeRight: 0,
        safeBottom: 0,
        safeLeft: 0,
        cornerRadius: 0,
        annotations: [],
        trailPoints: [],
        cards: [],
        taskTrail: null,
    });
    const [orbState, setOrbState] = useState<AppStateKind>('idle');
    const [orbVisible, setOrbVisible] = useState(false);
    const [tool, setTool] = useState<DrawTool>('freehand_path');
    const [color, setColor] = useState<string>(aviAccent);
    const [customColorPicked, setCustomColorPicked] = useState(false);
    const [draft, setDraft] = useState<CanvasAnnotation | null>(null);
    const startRef = useRef<Point2D | null>(null);
    const cardRefs = useRef<Record<string, HTMLDivElement | null>>({});

    useTheme(settings?.theme, true, settings?.accentColor);

    useEffect(() => {
        if (!customColorPicked) {
            setColor(aviAccent);
        }
    }, [aviAccent, customColorPicked]);

    useEffect(() => {
        void aviApi
            .getCanvasSnapshot()
            .then(setSnapshot)
            .catch(() => {});
        void aviApi
            .getOrbSnapshot()
            .then((o) => {
                setOrbState(o.state);
                setOrbVisible(o.visible);
            })
            .catch(() => {});

        const unlistenCanvas = subscribeTauriEvent<CanvasSnapshot>('avi://canvas', (event) => {
            setSnapshot(event.payload);
        });
        const unlistenOrb = subscribeTauriEvent<OrbSnapshot>('avi://orb', (event) => {
            setOrbState(event.payload.state);
            setOrbVisible(event.payload.visible);
        });

        return () => {
            unlistenCanvas();
            unlistenOrb();
        };
    }, []);

    const visibleCards = useMemo(() => {
        if (!snapshot.displayId) return snapshot.cards;
        return snapshot.cards.filter(
            (card) => !card.displayId || card.displayId === snapshot.displayId
        );
    }, [snapshot.cards, snapshot.displayId]);

    useEffect(() => {
        const syncHitRects = () => {
            const rects: HitRect[] = [];
            for (const card of visibleCards) {
                const el = cardRefs.current[card.id];
                if (!el) continue;
                const r = el.getBoundingClientRect();
                if (r.width > 0 && r.height > 0) {
                    rects.push({
                        x: r.left + snapshot.displayX,
                        y: r.top + snapshot.displayY,
                        width: r.width,
                        height: r.height,
                    });
                }
            }
            void aviApi.updateCanvasHitRects(rects).catch(() => {});
        };
        const timerInitial = window.setTimeout(syncHitRects, 40);
        const timerBuilt = window.setTimeout(syncHitRects, 680);
        const timerSettled = window.setTimeout(syncHitRects, 1050);
        return () => {
            window.clearTimeout(timerInitial);
            window.clearTimeout(timerBuilt);
            window.clearTimeout(timerSettled);
        };
    }, [visibleCards, snapshot.displayX, snapshot.displayY]);

    useEffect(() => {
        if (!snapshot.interactive) return;
        const onKey = (ev: KeyboardEvent) => {
            if (ev.key === 'Escape') {
                void aviApi.setCanvasInteractive(false);
            }
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [snapshot.interactive]);

    const toScreen = (ev: PointerEvent<SVGSVGElement>): Point2D => ({
        x: ev.clientX + snapshot.displayX,
        y: ev.clientY + snapshot.displayY,
    });

    const handlePointerDown = (ev: PointerEvent<SVGSVGElement>) => {
        if (!snapshot.interactive) return;
        const pt = toScreen(ev);
        startRef.current = pt;
        ev.currentTarget.setPointerCapture(ev.pointerId);

        setDraft({
            id: 'draft',
            kind: tool as AnnotationKind,
            x: pt.x,
            y: pt.y,
            width: 0,
            height: 0,
            toX: pt.x,
            toY: pt.y,
            points: [pt],
            label: null,
            stepNumber: null,
            color,
            expiresAtMs: null,
        });
    };

    const handlePointerMove = (ev: PointerEvent<SVGSVGElement>) => {
        if (!snapshot.interactive || !startRef.current || !draft) return;
        const pt = toScreen(ev);
        const start = startRef.current;

        if (tool === 'freehand_path') {
            setDraft({ ...draft, points: [...draft.points, pt] });
        } else if (tool === 'highlight_rect') {
            setDraft({
                ...draft,
                x: Math.min(start.x, pt.x),
                y: Math.min(start.y, pt.y),
                width: Math.abs(pt.x - start.x),
                height: Math.abs(pt.y - start.y),
            });
        } else if (tool === 'arrow_pointer') {
            setDraft({ ...draft, toX: pt.x, toY: pt.y });
        } else if (tool === 'spotlight_ring') {
            setDraft({ ...draft, x: pt.x, y: pt.y });
        }
    };

    const handlePointerUp = async () => {
        if (!draft) return;
        const completed = draft;
        setDraft(null);
        startRef.current = null;

        if (completed.kind === 'freehand_path' && completed.points.length < 2) {
            return;
        }
        if (
            completed.kind === 'highlight_rect' &&
            ((completed.width ?? 0) < 8 || (completed.height ?? 0) < 8)
        ) {
            return;
        }

        await aviApi.pushCanvasAnnotation({
            ...completed,
            id: `draw-${Date.now()}`,
        });
    };

    const handleSendToAvi = async () => {
        try {
            await aviApi.completeScreenAnnotation();
        } catch {
            await aviApi.setCanvasInteractive(false);
        }
    };

    const liveOrbPalette = getStatePalette(orbState, aviAccent);
    const swatches = [aviAccent, ...EXTRA_SWATCHES.filter((s) => s !== aviAccent)];
    const rawItems = draft ? [...snapshot.annotations, draft] : snapshot.annotations;
    const allItems = [
        ...rawItems.filter((item) => item.kind === 'card_panel'),
        ...rawItems.filter((item) => item.kind !== 'card_panel'),
    ];
    const ox = snapshot.displayX;
    const oy = snapshot.displayY;
    const showCursorTrail = Boolean(
        settings?.onboardingCompleted &&
        settings?.cursorCompanion.enabled &&
        settings?.cursorCompanion.trailEnabled &&
        orbVisible
    );
    const smoothTrail = showCursorTrail ? prepareTrailPoints(snapshot.trailPoints, ox, oy) : [];
    const trailTail = smoothTrail[0];
    const trailHead = smoothTrail[smoothTrail.length - 1];
    const trailSpan =
        trailTail && trailHead
            ? Math.hypot(trailHead.x - trailTail.x, trailHead.y - trailTail.y)
            : 0;
    const trailRibbonPath = trailSpan > 3 ? buildTaperedTrailPath(smoothTrail, 2.5) : '';
    const trailCorePath = trailSpan > 3 ? buildSmoothPath(smoothTrail) : '';

    const baseEdgeRadius = snapshot.cornerRadius > 0 ? Math.round(snapshot.cornerRadius) : 0;
    const innerSafeRadius =
        snapshot.cornerRadius > 0 ? Math.max(8, Math.round(snapshot.cornerRadius * 0.65)) : 8;
    const topLeftRadius =
        snapshot.safeTop === 0 && snapshot.safeLeft === 0 ? baseEdgeRadius : innerSafeRadius;
    const topRightRadius =
        snapshot.safeTop === 0 && snapshot.safeRight === 0 ? baseEdgeRadius : innerSafeRadius;
    const bottomLeftRadius =
        snapshot.safeBottom === 0 && snapshot.safeLeft === 0 ? baseEdgeRadius : innerSafeRadius;
    const bottomRightRadius =
        snapshot.safeBottom === 0 && snapshot.safeRight === 0 ? baseEdgeRadius : innerSafeRadius;

    return (
        <div
            className={`w-screen h-screen relative overflow-hidden bg-transparent ${
                snapshot.interactive
                    ? 'pointer-events-auto cursor-crosshair'
                    : 'pointer-events-none'
            }`}
        >
            {snapshot.interactive && (
                <div
                    className="absolute pointer-events-none transition-all duration-150"
                    style={{
                        top: snapshot.safeTop,
                        right: snapshot.safeRight,
                        bottom: snapshot.safeBottom,
                        left: snapshot.safeLeft,
                        borderTopLeftRadius: topLeftRadius,
                        borderTopRightRadius: topRightRadius,
                        borderBottomLeftRadius: bottomLeftRadius,
                        borderBottomRightRadius: bottomRightRadius,
                        border: `2px solid ${liveOrbPalette.secondary}`,
                        background: hexToRgba(liveOrbPalette.secondary, 0.04),
                    }}
                />
            )}

            <svg
                className="w-full h-full block"
                onPointerDown={handlePointerDown}
                onPointerMove={handlePointerMove}
                onPointerUp={() => void handlePointerUp()}
            >
                <defs>
                    <filter id="avi-glow" x="-20%" y="-20%" width="140%" height="140%">
                        <feGaussianBlur stdDeviation="2.5" result="blur" />
                        <feMerge>
                            <feMergeNode in="blur" />
                            <feMergeNode in="SourceGraphic" />
                        </feMerge>
                    </filter>
                    <filter id="avi-card-shadow" x="-15%" y="-15%" width="130%" height="135%">
                        <feDropShadow
                            dx="0"
                            dy="8"
                            stdDeviation="12"
                            floodColor="#000000"
                            floodOpacity="0.22"
                        />
                    </filter>
                </defs>

                {trailRibbonPath && trailTail && trailHead && (
                    <g>
                        <defs>
                            <linearGradient
                                id="avi-trail-fill"
                                gradientUnits="userSpaceOnUse"
                                x1={trailTail.x}
                                y1={trailTail.y}
                                x2={trailHead.x}
                                y2={trailHead.y}
                            >
                                <stop
                                    offset="0%"
                                    stopColor={liveOrbPalette.secondary}
                                    stopOpacity={0}
                                />
                                <stop
                                    offset="48%"
                                    stopColor={liveOrbPalette.secondary}
                                    stopOpacity={0.22}
                                />
                                <stop
                                    offset="100%"
                                    stopColor={liveOrbPalette.core}
                                    stopOpacity={0.55}
                                />
                            </linearGradient>
                            <linearGradient
                                id="avi-trail-core"
                                gradientUnits="userSpaceOnUse"
                                x1={trailTail.x}
                                y1={trailTail.y}
                                x2={trailHead.x}
                                y2={trailHead.y}
                            >
                                <stop offset="0%" stopColor={liveOrbPalette.core} stopOpacity={0} />
                                <stop
                                    offset="55%"
                                    stopColor={liveOrbPalette.core}
                                    stopOpacity={0.32}
                                />
                                <stop
                                    offset="100%"
                                    stopColor={liveOrbPalette.core}
                                    stopOpacity={0.78}
                                />
                            </linearGradient>
                        </defs>
                        <path d={trailRibbonPath} fill="url(#avi-trail-fill)" />
                        <path
                            d={trailCorePath}
                            fill="none"
                            stroke="url(#avi-trail-core)"
                            strokeWidth={1.25}
                            strokeLinecap="round"
                            strokeLinejoin="round"
                        />
                    </g>
                )}

                <CanvasAnnotationLayer
                    items={allItems}
                    ox={ox}
                    oy={oy}
                    defaultStrokeColor={liveOrbPalette.secondary}
                />
            </svg>

            <AnimatePresence mode="popLayout">
                {visibleCards.map((card) => (
                    <GenerativeCardView
                        key={card.id}
                        card={card}
                        accentColor={aviAccent}
                        ox={ox}
                        oy={oy}
                        cardRef={(el) => {
                            cardRefs.current[card.id] = el;
                        }}
                        onMove={(id, x, y) => {
                            setSnapshot((prev) => ({
                                ...prev,
                                cards: prev.cards.map((c) => (c.id === id ? { ...c, x, y } : c)),
                            }));
                            void aviApi.updateGenerativeCard(id, { x, y });
                        }}
                        onPin={(id, pinned) => {
                            void aviApi.updateGenerativeCard(id, { pinned });
                        }}
                        onExpand={(id, expanded) => {
                            void aviApi.updateGenerativeCard(id, { expanded });
                        }}
                        onDismiss={(id) => {
                            void aviApi.dismissGenerativeCard(id);
                        }}
                        onAction={(action) => {
                            void aviApi.executeUiAction(action);
                        }}
                    />
                ))}
            </AnimatePresence>

            <AnimatePresence>
                {snapshot.interactive && (
                    <DrawToolbar
                        safeTop={snapshot.safeTop}
                        tool={tool}
                        color={color}
                        swatches={swatches}
                        onSelectTool={setTool}
                        onPickColor={(swatch) => {
                            setCustomColorPicked(true);
                            setColor(swatch);
                        }}
                        onClear={() => void aviApi.clearCanvasAnnotations()}
                        onSendToAvi={() => void handleSendToAvi()}
                        onClose={() => void aviApi.setCanvasInteractive(false)}
                    />
                )}
            </AnimatePresence>
        </div>
    );
};
