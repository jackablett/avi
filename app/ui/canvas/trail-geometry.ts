import type { Point2D } from '@/api/types';

export const buildSmoothPath = (points: Point2D[]): string => {
    if (points.length === 0) return '';
    if (points.length === 1) {
        const p = points[0];
        return p ? `M ${p.x} ${p.y}` : '';
    }
    const first = points[0];
    if (!first) return '';
    let d = `M ${first.x} ${first.y}`;
    for (let i = 1; i < points.length - 1; i += 1) {
        const cur = points[i];
        const next = points[i + 1];
        if (!cur || !next) continue;
        const midX = (cur.x + next.x) / 2;
        const midY = (cur.y + next.y) / 2;
        d += ` Q ${cur.x} ${cur.y} ${midX} ${midY}`;
    }
    const last = points[points.length - 1];
    if (last) {
        d += ` L ${last.x} ${last.y}`;
    }
    return d;
};

export const prepareTrailPoints = (raw: Point2D[], ox: number, oy: number): Point2D[] => {
    const deduped: Point2D[] = [];
    for (const pt of raw) {
        const sx = pt.x - ox;
        const sy = pt.y - oy;
        const prev = deduped[deduped.length - 1];
        if (!prev || Math.hypot(sx - prev.x, sy - prev.y) >= 2.5) {
            deduped.push({ x: sx, y: sy });
        }
    }
    const firstPt = deduped[0];
    if (!firstPt || deduped.length < 3) return deduped;

    const smooth: Point2D[] = [firstPt];
    for (let i = 1; i < deduped.length - 1; i += 1) {
        const p0 = deduped[i - 1];
        const p1 = deduped[i];
        const p2 = deduped[i + 1];
        if (!p0 || !p1 || !p2) continue;
        const ax = (p0.x + p1.x) / 2;
        const ay = (p0.y + p1.y) / 2;
        const bx = (p1.x + p2.x) / 2;
        const by = (p1.y + p2.y) / 2;
        for (const t of [0.33, 0.67, 1]) {
            const mt = 1 - t;
            smooth.push({
                x: mt * mt * ax + 2 * mt * t * p1.x + t * t * bx,
                y: mt * mt * ay + 2 * mt * t * p1.y + t * t * by,
            });
        }
    }
    const tailEnd = deduped[deduped.length - 1];
    if (tailEnd) smooth.push(tailEnd);
    return smooth;
};

export const buildTaperedTrailPath = (pts: Point2D[], maxHalfWidth: number): string => {
    if (pts.length < 2) return '';
    const leftEdge: Point2D[] = [];
    const rightEdge: Point2D[] = [];
    const lastIdx = pts.length - 1;

    for (let i = 0; i < pts.length; i += 1) {
        const cur = pts[i];
        const prev = pts[Math.max(0, i - 1)];
        const next = pts[Math.min(lastIdx, i + 1)];
        if (!cur || !prev || !next) continue;
        const tx = next.x - prev.x;
        const ty = next.y - prev.y;
        const len = Math.hypot(tx, ty) || 1;
        const nx = -ty / len;
        const ny = tx / len;
        const progress = i / lastIdx;
        const hw = Math.pow(progress, 1.45) * maxHalfWidth;
        leftEdge.push({ x: cur.x + nx * hw, y: cur.y + ny * hw });
        rightEdge.push({ x: cur.x - nx * hw, y: cur.y - ny * hw });
    }

    const tail = pts[0];
    const head = pts[lastIdx];
    const beforeHead = pts[lastIdx - 1];
    const headLeft = leftEdge[leftEdge.length - 1];
    const headRight = rightEdge[rightEdge.length - 1];
    if (!tail || !head || !beforeHead || !headLeft || !headRight) return '';

    let d = `M ${tail.x.toFixed(1)} ${tail.y.toFixed(1)}`;
    for (let i = 1; i < leftEdge.length; i += 1) {
        const p = leftEdge[i];
        if (p) d += ` L ${p.x.toFixed(1)} ${p.y.toFixed(1)}`;
    }
    const radius = Math.hypot(headLeft.x - headRight.x, headLeft.y - headRight.y) / 2;
    if (radius > 0.2) {
        const capX = (head.x + (head.x - beforeHead.x) * 0.18).toFixed(1);
        const capY = (head.y + (head.y - beforeHead.y) * 0.18).toFixed(1);
        d += ` Q ${capX} ${capY} ${headRight.x.toFixed(1)} ${headRight.y.toFixed(1)}`;
    }
    for (let i = rightEdge.length - 2; i >= 0; i -= 1) {
        const p = rightEdge[i];
        if (p) d += ` L ${p.x.toFixed(1)} ${p.y.toFixed(1)}`;
    }
    d += ' Z';
    return d;
};
