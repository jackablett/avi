import type { AppSettings, ProviderView } from '@/api/types';
import { MorphOrbSlot } from '@/ui/components/morph-orb-slot';
import { ShortcutKeycaps } from '@/ui/controls/shortcut-keycaps';

export interface StarterChip {
    label: string;
    action: () => void;
}

export const EmptyStage = ({
    discoveringModels,
    settings,
    activeProvider,
    workspaceLabel,
    starterChips,
    onFocusInput,
}: {
    discoveringModels: boolean;
    settings: AppSettings | null;
    activeProvider: ProviderView | null | undefined;
    workspaceLabel: string;
    starterChips: StarterChip[];
    onFocusInput: () => void;
}) => (
    <div className="flex-1 flex flex-col items-center justify-center text-center py-8 gap-4">
        <MorphOrbSlot
            state={discoveringModels ? 'executing' : 'idle'}
            size={54}
            seasonal
            accentColor={settings?.accentColor}
            onClick={onFocusInput}
        />

        <div className="space-y-1">
            <h1 className="text-[22px] font-display font-semibold tracking-tight text-[var(--avi-text)]">
                Always within reach.
            </h1>
            <p className="text-xs text-[var(--avi-text-muted)] flex items-center justify-center gap-1.5 flex-wrap">
                <span>{activeProvider?.config.name ?? 'Configure an engine in Settings'}</span>
                <span>·</span>
                <span>{workspaceLabel}</span>
                <span>·</span>
                <ShortcutKeycaps
                    shortcut={settings?.shortcuts.toggleCommand ?? 'Alt+Space'}
                    className="inline-flex align-middle"
                />
            </p>
        </div>

        <div className="flex flex-wrap items-center justify-center gap-1.5 max-w-lg pt-1">
            {starterChips.map((chip) => (
                <button
                    key={chip.label}
                    type="button"
                    onClick={chip.action}
                    className="rounded-[7px] px-2.5 py-1 border border-transparent bg-[var(--avi-surface-elevated)] hover:border-[var(--avi-border)] hover:bg-[var(--avi-surface-hover)] text-[11.5px] font-medium text-[var(--avi-text-secondary)] hover:text-[var(--avi-text)] transition-colors cursor-pointer whitespace-nowrap"
                >
                    {chip.label}
                </button>
            ))}
        </div>
    </div>
);
