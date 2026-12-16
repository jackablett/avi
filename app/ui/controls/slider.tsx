interface SliderProps {
    label: string;
    value: number;
    min: number;
    max: number;
    step: number;
    displayValue?: string;
    onChange: (value: number) => void;
}

export const Slider = ({ label, value, min, max, step, displayValue, onChange }: SliderProps) => (
    <div className="py-2.5 border-b border-[var(--avi-border)] last:border-b-0 flex flex-col gap-1.5">
        <div className="flex items-center justify-between">
            <span className="text-[13px] font-medium text-[var(--avi-text)]">{label}</span>
            <span className="text-[11px] font-mono tabular-nums text-[var(--avi-text-secondary)]">
                {displayValue ?? value.toFixed(2)}
            </span>
        </div>
        <input
            type="range"
            min={min}
            max={max}
            step={step}
            value={value}
            onChange={(e) => onChange(Number(e.target.value))}
            aria-label={label}
            className="w-full cursor-pointer accent-[var(--avi-accent)]"
        />
    </div>
);
