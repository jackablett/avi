import { motion } from 'motion/react';
import type { CanvasAnnotation } from '@/api/types';
import { hexToRgba } from '@/shared/accent';
import { buildSmoothPath } from './trail-geometry';

export const CanvasAnnotationLayer = ({
    items,
    ox,
    oy,
    defaultStrokeColor,
}: {
    items: CanvasAnnotation[];
    ox: number;
    oy: number;
    defaultStrokeColor: string;
}) => (
    <>
        {items.map((item) => {
            const lx = item.x - ox;
            const ly = item.y - oy;
            const strokeColor = item.color || defaultStrokeColor;
            const isAiStroke = item.id !== 'draft' && !item.id.startsWith('draw-');

            if (item.kind === 'card_panel') {
                const w = item.width ?? 280;
                const h = item.height ?? 200;
                const hasHeader = Boolean(item.label && item.label.trim().length > 0);
                return (
                    <g key={item.id}>
                        <rect
                            x={lx}
                            y={ly}
                            width={w}
                            height={h}
                            rx={12}
                            fill="var(--avi-card-bg)"
                            stroke="var(--avi-card-border)"
                            strokeWidth={1}
                            filter="url(#avi-card-shadow)"
                        />
                        {hasHeader && (
                            <>
                                <line
                                    x1={lx}
                                    y1={ly + 34}
                                    x2={lx + w}
                                    y2={ly + 34}
                                    stroke="var(--avi-border)"
                                    strokeWidth={1}
                                />
                                <rect
                                    x={lx + 13}
                                    y={ly + 13}
                                    width={8}
                                    height={8}
                                    rx={1.5}
                                    fill={strokeColor}
                                />
                                <text
                                    x={lx + 29}
                                    y={ly + 21}
                                    fill="var(--avi-text)"
                                    fontSize={12.5}
                                    fontWeight={600}
                                >
                                    {item.label}
                                </text>
                            </>
                        )}
                    </g>
                );
            }

            if (item.kind === 'freehand_path') {
                const shifted = item.points.map((p) => ({ x: p.x - ox, y: p.y - oy }));
                return (
                    <motion.path
                        key={item.id}
                        d={buildSmoothPath(shifted)}
                        fill="none"
                        stroke={strokeColor}
                        strokeWidth={2.5}
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        filter="url(#avi-glow)"
                        initial={isAiStroke ? { pathLength: 0, opacity: 0.45 } : false}
                        animate={{ pathLength: 1, opacity: 1 }}
                        transition={{ duration: 0.48, ease: [0.22, 1, 0.36, 1] }}
                    />
                );
            }

            if (item.kind === 'highlight_rect') {
                const w = item.width ?? 120;
                const h = item.height ?? 60;
                return (
                    <motion.g
                        key={item.id}
                        initial={isAiStroke ? { opacity: 0.2, scale: 0.3 } : false}
                        animate={{ opacity: 1, scale: 1 }}
                        style={{ transformOrigin: `${lx}px ${ly}px` }}
                        transition={{ duration: 0.45, ease: [0.16, 1, 0.3, 1] }}
                    >
                        <motion.rect
                            x={lx}
                            y={ly}
                            width={w}
                            height={h}
                            rx={8}
                            fill={hexToRgba(strokeColor, 0.08)}
                            stroke={strokeColor}
                            strokeWidth={2}
                            filter="url(#avi-glow)"
                            initial={isAiStroke ? { pathLength: 0 } : false}
                            animate={{ pathLength: 1 }}
                            transition={{ duration: 0.52, ease: [0.22, 1, 0.36, 1] }}
                        />
                        {item.label && (
                            <g transform={`translate(${lx + 8}, ${Math.max(28, ly - 10)})`}>
                                <rect
                                    x={0}
                                    y={-18}
                                    width={Math.min(260, item.label.length * 7.5 + 20)}
                                    height={24}
                                    rx={6}
                                    fill="var(--avi-popover-bg)"
                                    stroke="var(--avi-card-border)"
                                    strokeWidth={1}
                                />
                                <text
                                    x={10}
                                    y={-2}
                                    fill="var(--avi-text)"
                                    fontSize={12}
                                    fontWeight={500}
                                >
                                    {item.stepNumber
                                        ? `${item.stepNumber}. ${item.label}`
                                        : item.label}
                                </text>
                            </g>
                        )}
                    </motion.g>
                );
            }

            if (item.kind === 'spotlight_ring') {
                return (
                    <motion.g
                        key={item.id}
                        initial={isAiStroke ? { opacity: 0.25, scale: 0.55 } : false}
                        animate={{ opacity: 1, scale: 1 }}
                        style={{ transformOrigin: `${lx}px ${ly}px` }}
                        transition={{ type: 'spring', stiffness: 360, damping: 24 }}
                    >
                        <motion.circle
                            cx={lx}
                            cy={ly}
                            r={36}
                            fill={hexToRgba(strokeColor, 0.1)}
                            stroke={strokeColor}
                            strokeWidth={2}
                            filter="url(#avi-glow)"
                            initial={isAiStroke ? { pathLength: 0 } : false}
                            animate={{ pathLength: 1 }}
                            transition={{ duration: 0.45, ease: [0.22, 1, 0.36, 1] }}
                        />
                        <circle
                            cx={lx}
                            cy={ly}
                            r={48}
                            fill="none"
                            stroke={strokeColor}
                            strokeOpacity={0.35}
                            strokeWidth={1}
                        />
                        {item.label && (
                            <g transform={`translate(${lx}, ${ly + 58})`}>
                                <rect
                                    x={-((item.label.length * 7.2 + 20) / 2)}
                                    y={-15}
                                    width={Math.min(280, item.label.length * 7.2 + 20)}
                                    height={22}
                                    rx={6}
                                    fill="var(--avi-popover-bg)"
                                    stroke="var(--avi-card-border)"
                                    strokeWidth={1}
                                />
                                <text
                                    x={0}
                                    y={0}
                                    textAnchor="middle"
                                    fill="var(--avi-text)"
                                    fontSize={12}
                                    fontWeight={500}
                                >
                                    {item.label}
                                </text>
                            </g>
                        )}
                    </motion.g>
                );
            }

            if (item.kind === 'arrow_pointer') {
                const tx = (item.toX ?? item.x + 80) - ox;
                const ty = (item.toY ?? item.y + 80) - oy;
                const dx = tx - lx;
                const dy = ty - ly;
                const len = Math.hypot(dx, dy);
                const headLen = Math.min(15, Math.max(7, len * 0.28));
                const angle = Math.atan2(dy, dx);
                const spread = Math.PI / 6.5;
                const wing1X = tx - headLen * Math.cos(angle - spread);
                const wing1Y = ty - headLen * Math.sin(angle - spread);
                const wing2X = tx - headLen * Math.cos(angle + spread);
                const wing2Y = ty - headLen * Math.sin(angle + spread);
                const shaftEndX = len > headLen ? tx - headLen * 0.55 * Math.cos(angle) : tx;
                const shaftEndY = len > headLen ? ty - headLen * 0.55 * Math.sin(angle) : ty;
                return (
                    <motion.g
                        key={item.id}
                        initial={isAiStroke ? { opacity: 0.35 } : false}
                        animate={{ opacity: 1 }}
                        transition={{ duration: 0.25 }}
                    >
                        <motion.line
                            x1={lx}
                            y1={ly}
                            x2={shaftEndX}
                            y2={shaftEndY}
                            stroke={strokeColor}
                            strokeWidth={2.5}
                            strokeLinecap="round"
                            filter="url(#avi-glow)"
                            initial={isAiStroke ? { pathLength: 0 } : false}
                            animate={{ pathLength: 1 }}
                            transition={{ duration: 0.42, ease: [0.22, 1, 0.36, 1] }}
                        />
                        {len > 2 && (
                            <motion.polygon
                                points={`${tx},${ty} ${wing1X},${wing1Y} ${wing2X},${wing2Y}`}
                                fill={strokeColor}
                                stroke={strokeColor}
                                strokeWidth={1.2}
                                strokeLinejoin="round"
                                filter="url(#avi-glow)"
                                initial={isAiStroke ? { opacity: 0, scale: 0.4 } : false}
                                animate={{ opacity: 1, scale: 1 }}
                                style={{ transformOrigin: `${tx}px ${ty}px` }}
                                transition={{ delay: isAiStroke ? 0.28 : 0, duration: 0.2 }}
                            />
                        )}
                        {item.label && (
                            <g transform={`translate(${lx}, ${ly - 10})`}>
                                <rect
                                    x={-4}
                                    y={-15}
                                    width={Math.min(260, item.label.length * 7.2 + 16)}
                                    height={20}
                                    rx={5}
                                    fill="var(--avi-popover-bg)"
                                    stroke="var(--avi-card-border)"
                                    strokeWidth={1}
                                />
                                <text
                                    x={4}
                                    y={-1}
                                    fill="var(--avi-text)"
                                    fontSize={11.5}
                                    fontWeight={500}
                                >
                                    {item.label}
                                </text>
                            </g>
                        )}
                    </motion.g>
                );
            }

            return (
                <g key={item.id} transform={`translate(${lx}, ${ly})`}>
                    <rect
                        x={0}
                        y={0}
                        width={Math.min(280, (item.label?.length ?? 8) * 7.5 + 24)}
                        height={28}
                        rx={6}
                        fill="var(--avi-surface-solid)"
                        stroke={strokeColor}
                        strokeWidth={1}
                    />
                    <text x={12} y={18} fill="var(--avi-text)" fontSize={12} fontWeight={500}>
                        {item.label}
                    </text>
                </g>
            );
        })}
    </>
);
