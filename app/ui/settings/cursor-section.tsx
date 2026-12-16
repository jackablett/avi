import { useState } from 'react';
import type { AppSettings, AppStateKind, OrbPositionPreset } from '@/api/types';
import { AviOrb } from '@/ui/components/avi-orb';
import {
    SectionHeader,
    SettingRow,
    SurfaceCard,
    SurfaceGroup,
    ToggleRow,
} from '@/ui/controls/section-card';
import { SelectMenu } from '@/ui/controls/select-menu';
import { Slider } from '@/ui/controls/slider';

const ORB_STATES: AppStateKind[] = [
    'idle',
    'listening',
    'thinking',
    'executing',
    'awaiting_approval',
    'completed',
    'error',
];

const CORNERS: { value: OrbPositionPreset; label: string }[] = [
    { value: 'top_left', label: 'Top left' },
    { value: 'top_right', label: 'Top right' },
    { value: 'bottom_left', label: 'Bottom left' },
    { value: 'bottom_right', label: 'Bottom right' },
];

export const CursorSection = ({
    settings,
    onPatch,
}: {
    settings: AppSettings;
    onPatch: (patch: Partial<AppSettings>) => Promise<void>;
}) => {
    const [previewState, setPreviewState] = useState<AppStateKind>('idle');
    const cc = settings.cursorCompanion;

    const updateCc = (patch: Partial<typeof cc>) =>
        void onPatch({ cursorCompanion: { ...cc, ...patch } });

    return (
        <>
            <SectionHeader
                title="Cursor companion"
                subtitle="Configure Avi's ambient cursor pet, smoothing, roaming trail, and state animations."
            />

            <SurfaceCard className="mb-4 flex items-center justify-between gap-4">
                <div className="flex items-center gap-3">
                    <AviOrb
                        state={previewState}
                        size={42}
                        scale={cc.orbScale}
                        accentColor={settings.accentColor}
                    />
                    <div>
                        <div className="text-xs font-medium capitalize">
                            {previewState.replace('_', ' ')}
                        </div>
                        <div className="text-[11px] text-[var(--avi-text-secondary)] mt-0.5">
                            Preview each cursor buddy state.
                        </div>
                    </div>
                </div>
                <SelectMenu
                    value={previewState}
                    options={ORB_STATES.map((st) => ({
                        value: st,
                        label: st.replace('_', ' '),
                    }))}
                    onChange={(val) => setPreviewState(val as AppStateKind)}
                />
            </SurfaceCard>

            <SurfaceGroup>
                <ToggleRow
                    title="Enable cursor companion"
                    description="Display the ambient click-through Avi orb on your desktop."
                    checked={cc.enabled}
                    onChange={(enabled) => updateCc({ enabled })}
                />
                <ToggleRow
                    title="Follow cursor"
                    description="Track your native cursor smoothly across monitors and spaces."
                    checked={cc.followCursor}
                    onChange={(followCursor) => updateCc({ followCursor })}
                />
                <ToggleRow
                    title="Autonomous roaming & orbiting"
                    description="Allow Avi to orbit while working or glide toward annotated windows."
                    checked={cc.allowAutonomousRoaming}
                    onChange={(allowAutonomousRoaming) => updateCc({ allowAutonomousRoaming })}
                />
                <ToggleRow
                    title="Motion trail"
                    description="Show a luminous comet trail when Avi glides across long cursor moves or autonomous actions."
                    checked={cc.trailEnabled}
                    onChange={(trailEnabled) => updateCc({ trailEnabled })}
                />
                <SettingRow
                    title="Anchor corner"
                    description="Where Avi rests relative to your cursor pointer."
                    control={
                        <SelectMenu
                            value={cc.preset}
                            options={CORNERS}
                            onChange={(val) => updateCc({ preset: val as OrbPositionPreset })}
                        />
                    }
                />
                <Slider
                    label="Follow responsiveness"
                    value={cc.smoothing}
                    min={0.08}
                    max={0.85}
                    step={0.02}
                    displayValue={`${Math.round(cc.smoothing * 100)}%`}
                    onChange={(smoothing) => updateCc({ smoothing })}
                />
                <Slider
                    label="Cursor buddy scale"
                    value={cc.orbScale}
                    min={0.75}
                    max={1.45}
                    step={0.05}
                    displayValue={`${cc.orbScale.toFixed(2)}x`}
                    onChange={(orbScale) => updateCc({ orbScale })}
                />
            </SurfaceGroup>
        </>
    );
};
