import { motion } from 'motion/react';
import type { BarDatum, FlowLink, FlowNode, PlotDot, PlotSeries } from '@/api/types';
import { hexToRgba } from '@/shared/accent';
import { resolveToneColor } from './tone';

export const BarsBlockView = ({
    bars,
    unit,
    blockIndex,
    animateBuild,
    accentColor,
}: {
    bars: BarDatum[];
    unit?: string;
    blockIndex: number;
    animateBuild: boolean;
    accentColor: string;
}) => {
    const maxVal = Math.max(1, ...bars.map((b) => Math.abs(b.value)));
    return (
        <div className="flex flex-col gap-2.5">
            {bars.map((bar, idx) => {
                const pct = Math.max(4, (Math.abs(bar.value) / maxVal) * 100);
                const barColor = resolveToneColor(bar.tone, accentColor);
                return (
                    <div key={`${bar.label}-${idx}`} className="flex flex-col gap-1">
                        <div className="flex items-center justify-between text-xs">
                            <span className="font-medium truncate text-[var(--avi-text)]">
                                {bar.label}
                            </span>
                            <span className="font-mono text-[11px] tabular-nums text-[var(--avi-text-secondary)]">
                                {bar.value}
                                {unit ? ` ${unit}` : ''}
                            </span>
                        </div>
                        <div className="h-1.5 rounded-[2px] bg-[var(--avi-border)] overflow-hidden">
                            <motion.div
                                className="h-full rounded-[2px]"
                                initial={animateBuild ? { width: '0%' } : false}
                                animate={{ width: `${pct}%` }}
                                transition={{
                                    duration: 0.55,
                                    delay: animateBuild ? 0.42 + blockIndex * 0.08 + idx * 0.05 : 0,
                                    ease: [0.22, 1, 0.36, 1],
                                }}
                                style={{ backgroundColor: barColor }}
                            />
                        </div>
                    </div>
                );
            })}
        </div>
    );
};

export const GraphBlockView = ({
    plots = [],
    dots = [],
    xLabel,
    yLabel,
    accentColor,
}: {
    plots?: PlotSeries[];
    dots?: PlotDot[];
    xLabel?: string;
    yLabel?: string;
    accentColor: string;
}) => {
    const allPoints = [...plots.flatMap((s) => s.points), ...dots.map((d) => ({ x: d.x, y: d.y }))];
    if (allPoints.length === 0) return null;

    const xs = allPoints.map((p) => p.x);
    const ys = allPoints.map((p) => p.y);
    const minX = Math.min(...xs);
    const maxX = Math.max(...xs);
    const minY = Math.min(...ys);
    const maxY = Math.max(...ys);
    const spanX = maxX - minX || 1;
    const spanY = maxY - minY || 1;

    const W = 292;
    const H = 148;
    const padL = 34;
    const padR = 14;
    const padT = 14;
    const padB = 26;
    const plotW = W - padL - padR;
    const plotH = H - padT - padB;

    const mapX = (x: number) => padL + ((x - minX) / spanX) * plotW;
    const mapY = (y: number) => padT + plotH - ((y - minY) / spanY) * plotH;

    return (
        <div className="rounded-[8px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] p-2.5">
            <svg viewBox={`0 0 ${W} ${H}`} className="w-full h-auto block">
                {[0, 0.5, 1].map((t) => {
                    const gy = padT + plotH * t;
                    const val = maxY - spanY * t;
                    return (
                        <g key={t}>
                            <line
                                x1={padL}
                                y1={gy}
                                x2={W - padR}
                                y2={gy}
                                stroke="var(--avi-border)"
                                strokeDasharray="2 3"
                            />
                            <text
                                x={padL - 5}
                                y={gy + 3}
                                textAnchor="end"
                                fontSize={8.5}
                                fill="var(--avi-text-muted)"
                            >
                                {Number.isInteger(val) ? val : val.toFixed(1)}
                            </text>
                        </g>
                    );
                })}

                {plots.map((series, idx) => {
                    const color = resolveToneColor(series.tone, accentColor);
                    const d = series.points
                        .map(
                            (p, i) =>
                                `${i === 0 ? 'M' : 'L'} ${mapX(p.x).toFixed(1)} ${mapY(p.y).toFixed(1)}`
                        )
                        .join(' ');
                    return (
                        <motion.path
                            key={series.label ?? idx}
                            d={d}
                            fill="none"
                            stroke={color}
                            strokeWidth={2.2}
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            initial={{ pathLength: 0, opacity: 0.4 }}
                            animate={{ pathLength: 1, opacity: 1 }}
                            transition={{
                                duration: 0.65,
                                delay: 0.25 + idx * 0.1,
                                ease: [0.22, 1, 0.36, 1],
                            }}
                        />
                    );
                })}

                {dots.map((dot, idx) => (
                    <g key={`${dot.x}-${dot.y}-${idx}`}>
                        <circle cx={mapX(dot.x)} cy={mapY(dot.y)} r={3.5} fill={accentColor} />
                        {dot.label && (
                            <text
                                x={mapX(dot.x)}
                                y={mapY(dot.y) - 7}
                                textAnchor="middle"
                                fontSize={8.5}
                                fill="var(--avi-text)"
                            >
                                {dot.label}
                            </text>
                        )}
                    </g>
                ))}

                <text x={padL} y={H - 6} fontSize={8.5} fill="var(--avi-text-muted)">
                    {Number.isInteger(minX) ? minX : minX.toFixed(1)}
                </text>
                <text
                    x={W - padR}
                    y={H - 6}
                    textAnchor="end"
                    fontSize={8.5}
                    fill="var(--avi-text-muted)"
                >
                    {Number.isInteger(maxX) ? maxX : maxX.toFixed(1)}
                </text>
                {(xLabel || yLabel) && (
                    <text
                        x={W / 2}
                        y={H - 6}
                        textAnchor="middle"
                        fontSize={8.5}
                        fill="var(--avi-text-muted)"
                    >
                        {xLabel ?? yLabel}
                    </text>
                )}
            </svg>
        </div>
    );
};

export const FlowBlockView = ({
    nodes,
    links = [],
    accentColor,
}: {
    nodes: FlowNode[];
    links?: FlowLink[];
    accentColor: string;
}) => {
    if (nodes.length === 0) return null;
    const cols = Math.min(3, Math.max(1, Math.ceil(Math.sqrt(nodes.length))));
    const nodeW = 104;
    const nodeH = 34;
    const gapX = 28;
    const gapY = 26;
    const positions = new Map<string, { x: number; y: number; tone?: string; label: string }>();

    nodes.forEach((n, idx) => {
        const col = idx % cols;
        const row = Math.floor(idx / cols);
        positions.set(n.id, {
            x: 10 + col * (nodeW + gapX),
            y: 10 + row * (nodeH + gapY),
            tone: n.tone,
            label: n.label,
        });
    });

    const rowsCount = Math.ceil(nodes.length / cols);
    const svgW = 20 + cols * nodeW + (cols - 1) * gapX;
    const svgH = 20 + rowsCount * nodeH + (rowsCount - 1) * gapY;

    return (
        <div className="rounded-[8px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] p-2.5 overflow-x-auto">
            <svg viewBox={`0 0 ${svgW} ${svgH}`} className="w-full h-auto block">
                {links.map((link, idx) => {
                    const from = positions.get(link.from);
                    const to = positions.get(link.to);
                    if (!from || !to) return null;
                    const x1 = from.x + nodeW / 2;
                    const y1 = from.y + nodeH / 2;
                    const x2 = to.x + nodeW / 2;
                    const y2 = to.y + nodeH / 2;
                    const angle = Math.atan2(y2 - y1, x2 - x1);
                    const tipLen = 6;
                    const spread = Math.PI / 6;
                    const w1x = x2 - tipLen * Math.cos(angle - spread);
                    const w1y = y2 - tipLen * Math.sin(angle - spread);
                    const w2x = x2 - tipLen * Math.cos(angle + spread);
                    const w2y = y2 - tipLen * Math.sin(angle + spread);
                    return (
                        <g key={`${link.from}-${link.to}-${idx}`}>
                            <line
                                x1={x1}
                                y1={y1}
                                x2={x2}
                                y2={y2}
                                stroke="var(--avi-text-muted)"
                                strokeWidth={1.3}
                            />
                            <polygon
                                points={`${x2},${y2} ${w1x},${w1y} ${w2x},${w2y}`}
                                fill="var(--avi-text-muted)"
                            />
                            {link.label && (
                                <text
                                    x={(x1 + x2) / 2}
                                    y={(y1 + y2) / 2 - 4}
                                    textAnchor="middle"
                                    fontSize={8.5}
                                    fill="var(--avi-text-secondary)"
                                >
                                    {link.label}
                                </text>
                            )}
                        </g>
                    );
                })}
                {nodes.map((node) => {
                    const pos = positions.get(node.id);
                    if (!pos) return null;
                    const color = resolveToneColor(pos.tone, accentColor);
                    return (
                        <g key={node.id}>
                            <rect
                                x={pos.x}
                                y={pos.y}
                                width={nodeW}
                                height={nodeH}
                                rx={8}
                                fill="var(--avi-surface)"
                                stroke={hexToRgba(color, 0.7)}
                                strokeWidth={1.2}
                            />
                            <text
                                x={pos.x + nodeW / 2}
                                y={pos.y + nodeH / 2 + 3.5}
                                textAnchor="middle"
                                fontSize={10}
                                fontWeight={500}
                                fill="var(--avi-text)"
                            >
                                {node.label.slice(0, 15)}
                            </text>
                        </g>
                    );
                })}
            </svg>
        </div>
    );
};
