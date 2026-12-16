import { useState } from 'react';
import { ArrowRight, Check, Copy, ExternalLink, Send } from 'lucide-react';
import type { GenerativeAction, QuizQuestion, TimelineEvent } from '@/api/types';
import { resolveToneColor } from './tone';

const cleanNoteText = (raw: string): string =>
    raw
        .split('\n')
        .map((line) => line.replace(/^[-=_*~]{3,}\s*|\s*[-=_*~]{3,}$/g, '').trim())
        .filter((line) => line.length > 0 && !/^[-=_*~]{3,}$/.test(line))
        .join('\n');

export const NoteBlockView = ({
    text,
    tone,
    accentColor,
}: {
    text: string;
    tone?: string;
    accentColor: string;
}) => {
    const clean = cleanNoteText(text);
    if (!clean) return null;
    const color = resolveToneColor(tone, accentColor);
    return (
        <div
            className="rounded-[8px] px-3 py-2.5 text-[12.5px] leading-relaxed text-[var(--avi-text)] bg-[var(--avi-surface-elevated)] border-l-[3px] whitespace-pre-wrap selectable"
            style={{ borderLeftColor: color }}
        >
            {clean}
        </div>
    );
};

export const CheckableListView = ({
    items,
    ordered,
    checkable,
    accentColor,
}: {
    items: string[];
    ordered?: boolean;
    checkable?: boolean;
    accentColor: string;
}) => {
    const [checkedMap, setCheckedMap] = useState<Record<number, boolean>>({});

    return (
        <div className="flex flex-col gap-2">
            {items.map((item, idx) => {
                const done = Boolean(checkedMap[idx]);
                return (
                    <div
                        key={idx}
                        className="flex items-start gap-2.5 text-[12.5px] text-[var(--avi-text)]"
                    >
                        {checkable ? (
                            <button
                                type="button"
                                role="checkbox"
                                aria-checked={done}
                                onClick={() => setCheckedMap((prev) => ({ ...prev, [idx]: !done }))}
                                className="mt-0.5 w-4 h-4 rounded-[4px] border flex items-center justify-center shrink-0 cursor-pointer transition-colors"
                                style={{
                                    borderColor: done ? accentColor : 'var(--avi-border-strong)',
                                    backgroundColor: done ? accentColor : 'var(--avi-surface)',
                                }}
                            >
                                {done && <Check className="w-2.5 h-2.5 text-white stroke-[3]" />}
                            </button>
                        ) : (
                            <span className="text-[11px] text-[var(--avi-text-muted)] font-mono shrink-0 mt-0.5 tabular-nums">
                                {ordered ? `${idx + 1}.` : '•'}
                            </span>
                        )}
                        <span
                            className={`leading-snug ${
                                done ? 'line-through text-[var(--avi-text-muted)]' : ''
                            }`}
                        >
                            {item}
                        </span>
                    </div>
                );
            })}
        </div>
    );
};

export const TableBlockView = ({ columns, rows }: { columns: string[]; rows: string[][] }) => (
    <div className="rounded-[8px] border border-[var(--avi-border)] overflow-x-auto">
        <table className="w-full text-left border-collapse text-xs">
            <thead>
                <tr className="border-b border-[var(--avi-border)] bg-[var(--avi-surface-elevated)]">
                    {columns.map((col, idx) => (
                        <th
                            key={idx}
                            className="px-3 py-1.5 text-[11px] font-semibold text-[var(--avi-text)]"
                        >
                            {col}
                        </th>
                    ))}
                </tr>
            </thead>
            <tbody>
                {rows.map((row, rIdx) => (
                    <tr key={rIdx} className="border-b border-[var(--avi-border)] last:border-b-0">
                        {row.map((cell, cIdx) => (
                            <td
                                key={cIdx}
                                className="px-3 py-1.5 tabular-nums text-[var(--avi-text-secondary)]"
                            >
                                {cell}
                            </td>
                        ))}
                    </tr>
                ))}
            </tbody>
        </table>
    </div>
);

export const TimelineBlockView = ({
    events,
    accentColor,
}: {
    events: TimelineEvent[];
    accentColor: string;
}) => (
    <div className="flex flex-col gap-2.5 pl-3.5 border-l border-[var(--avi-border-strong)]">
        {events.map((ev, idx) => (
            <div key={idx} className="relative text-xs">
                <span
                    className="absolute -left-[18px] top-1.5 w-2 h-2 rounded-[1px]"
                    style={{ backgroundColor: accentColor }}
                />
                <div className="text-[10.5px] font-medium" style={{ color: accentColor }}>
                    {ev.when}
                </div>
                <div className="text-[var(--avi-text)] leading-snug">{ev.text}</div>
            </div>
        ))}
    </div>
);

export const QuizBlockView = ({
    questions,
    accentColor,
}: {
    questions: QuizQuestion[];
    accentColor: string;
}) => {
    const [picked, setPicked] = useState<Record<number, string>>({});

    return (
        <div className="flex flex-col gap-3">
            {questions.map((q, idx) => {
                const selected = picked[idx];
                return (
                    <div
                        key={idx}
                        className="rounded-[8px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] p-3 flex flex-col gap-2"
                    >
                        <div className="text-[12.5px] font-medium text-[var(--avi-text)]">
                            {q.text}
                        </div>
                        <div className="flex flex-col gap-1.5">
                            {q.options.map((opt) => {
                                const isChosen = selected === opt;
                                const isCorrect = opt === q.answer;
                                const toneClass = !selected
                                    ? 'border-[var(--avi-border)] bg-[var(--avi-surface)] hover:border-[var(--avi-border-strong)]'
                                    : isCorrect
                                      ? 'border-[var(--avi-border-strong)] bg-[var(--avi-surface-hover)] font-medium text-[var(--avi-text)]'
                                      : isChosen
                                        ? 'border-[var(--avi-border-strong)] bg-[var(--avi-surface)] text-[var(--avi-text-secondary)]'
                                        : 'border-[var(--avi-border)] bg-[var(--avi-surface)] opacity-55';
                                return (
                                    <button
                                        key={opt}
                                        type="button"
                                        onClick={() =>
                                            setPicked((prev) => ({ ...prev, [idx]: opt }))
                                        }
                                        style={
                                            !selected && isChosen
                                                ? { borderColor: accentColor }
                                                : undefined
                                        }
                                        className={`rounded-[8px] px-3 py-1.5 border text-left text-xs cursor-pointer transition-colors flex items-center justify-between gap-2 ${toneClass}`}
                                    >
                                        <span>{opt}</span>
                                        {selected && (isCorrect || isChosen) && (
                                            <span
                                                className="w-1.5 h-1.5 rounded-[1px] shrink-0"
                                                style={{
                                                    backgroundColor: isCorrect
                                                        ? 'var(--avi-success)'
                                                        : 'var(--avi-danger)',
                                                }}
                                            />
                                        )}
                                    </button>
                                );
                            })}
                        </div>
                        {selected && q.explain && (
                            <div className="text-[11px] text-[var(--avi-text-secondary)] pt-0.5 leading-relaxed">
                                {q.explain}
                            </div>
                        )}
                    </div>
                );
            })}
        </div>
    );
};

export const MathBlockView = ({ steps }: { steps: { expr: string; note?: string }[] }) => (
    <div className="flex flex-col gap-1.5">
        {steps.map((step, idx) => (
            <div
                key={idx}
                className="rounded-[8px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] px-3 py-1.5 flex items-center justify-between gap-2"
            >
                <code className="font-mono text-xs text-[var(--avi-text)] selectable">
                    {step.expr}
                </code>
                {step.note && (
                    <span className="text-[11px] text-[var(--avi-text-muted)]">{step.note}</span>
                )}
            </div>
        ))}
    </div>
);

export const ActionButtonBlockView = ({
    label,
    action,
    accentColor,
    onAction,
}: {
    label: string;
    action: GenerativeAction;
    accentColor: string;
    onAction: (action: GenerativeAction) => void;
}) => {
    const Icon = action.do === 'open' ? ExternalLink : action.do === 'copy' ? Copy : Send;
    return (
        <button
            type="button"
            onClick={() => onAction(action)}
            className="w-full h-7 px-3 rounded-[7px] border border-[var(--avi-border)] bg-[var(--avi-surface-elevated)] hover:bg-[var(--avi-surface-hover)] hover:border-[var(--avi-border-strong)] text-xs font-medium text-[var(--avi-text)] inline-flex items-center justify-between cursor-pointer transition-colors"
        >
            <span className="truncate">{label}</span>
            <span
                className="inline-flex items-center gap-1 shrink-0"
                style={{ color: accentColor }}
            >
                <Icon className="w-3.5 h-3.5" />
                <ArrowRight className="w-3.5 h-3.5" />
            </span>
        </button>
    );
};
