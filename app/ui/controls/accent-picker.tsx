import { ACCENT_PRESETS, DEFAULT_ACCENT_COLOR, normalizeHexColor } from '@/shared/accent';
import { cn } from '@/shared/cn';

interface AccentPickerProps {
    value: string;
    onChange: (hex: string) => void;
    compact?: boolean;
}

export const AccentPicker = ({ value, onChange, compact = false }: AccentPickerProps) => {
    const current = normalizeHexColor(value || DEFAULT_ACCENT_COLOR);
    const sizeClass = compact ? 'w-4 h-4' : 'w-5 h-5';

    return (
        <div className="flex items-center gap-2.5 flex-wrap py-0.5">
            {ACCENT_PRESETS.map((preset) => {
                const active = current === preset.hex;
                return (
                    <button
                        key={preset.hex}
                        type="button"
                        title={preset.name}
                        aria-label={`${preset.name} color`}
                        onClick={() => onChange(preset.hex)}
                        className={cn(
                            sizeClass,
                            'rounded-full cursor-pointer transition-shadow shrink-0'
                        )}
                        style={{
                            backgroundColor: preset.hex,
                            boxShadow: active
                                ? `0 0 0 1.5px var(--avi-surface-solid), 0 0 0 3px ${preset.hex}`
                                : 'inset 0 0 0 1px rgba(128, 128, 128, 0.22)',
                        }}
                    />
                );
            })}
            <label
                title="Custom color"
                className={cn(
                    'relative',
                    sizeClass,
                    'rounded-full cursor-pointer overflow-hidden shrink-0'
                )}
                style={{
                    background:
                        'conic-gradient(#FF453A, #FF9F0A, #30D158, #30B0C7, #0A84FF, #AF52DE, #FF2D55, #FF453A)',
                    boxShadow: 'inset 0 0 0 1px rgba(128, 128, 128, 0.25)',
                }}
            >
                <input
                    type="color"
                    aria-label="Custom Avi color"
                    value={current}
                    onChange={(e) => onChange(normalizeHexColor(e.target.value))}
                    className="opacity-0 absolute inset-0 w-full h-full cursor-pointer"
                />
            </label>
        </div>
    );
};
