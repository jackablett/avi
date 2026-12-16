interface SwitchProps {
    checked: boolean;
    onChange: (next: boolean) => void;
    ariaLabel?: string;
}

export const Switch = ({ checked, onChange, ariaLabel }: SwitchProps) => (
    <input
        type="checkbox"
        aria-label={ariaLabel}
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
        className="h-4 w-4 cursor-pointer shrink-0 accent-[var(--avi-accent)]"
    />
);
