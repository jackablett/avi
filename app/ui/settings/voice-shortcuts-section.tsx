import { useEffect, useState } from 'react';
import { RotateCcw, Volume2 } from 'lucide-react';
import { aviApi } from '@/api/client';
import { keyboardEventToShortcut } from '@/shared/shortcuts';
import type { AppSettings } from '@/api/types';
import { Button } from '@/ui/controls/button';
import { Input } from '@/ui/controls/input';
import { SectionHeader, SettingRow, SurfaceGroup, ToggleRow } from '@/ui/controls/section-card';
import { SelectMenu } from '@/ui/controls/select-menu';
import { ShortcutKeycaps } from '@/ui/controls/shortcut-keycaps';
import { Slider } from '@/ui/controls/slider';

const DEFAULT_SHORTCUTS: AppSettings['shortcuts'] = {
    toggleCommand: 'Alt+Space',
    toggleAnnotate: 'Alt+Shift+A',
    toggleOrb: 'Alt+Shift+O',
    toggleSpeech: 'Alt+Shift+V',
    toggleQuickChat: 'Alt+Shift+Space',
};

export const ShortcutsSection = ({
    settings,
    onPatch,
}: {
    settings: AppSettings;
    onPatch: (patch: Partial<AppSettings>) => Promise<void>;
}) => {
    const [recordingKey, setRecordingKey] = useState<keyof AppSettings['shortcuts'] | null>(null);

    useEffect(() => {
        if (!recordingKey) return;
        const onKeyDown = (ev: KeyboardEvent) => {
            ev.preventDefault();
            ev.stopPropagation();
            if (ev.key === 'Escape') {
                setRecordingKey(null);
                return;
            }
            const next = keyboardEventToShortcut(ev);
            if (next) {
                const keyToUpdate = recordingKey;
                setRecordingKey(null);
                void onPatch({
                    shortcuts: { ...settings.shortcuts, [keyToUpdate]: next },
                });
            }
        };
        window.addEventListener('keydown', onKeyDown, true);
        return () => window.removeEventListener('keydown', onKeyDown, true);
    }, [onPatch, recordingKey, settings.shortcuts]);

    const fields: ReadonlyArray<{
        key: keyof AppSettings['shortcuts'];
        label: string;
        description: string;
    }> = [
        {
            key: 'toggleCommand',
            label: 'Open / dismiss command window',
            description: 'Summon or hide Avi from any app.',
        },
        {
            key: 'toggleAnnotate',
            label: 'Draw and annotate on screen',
            description: 'Toggle interactive desktop drawing canvas.',
        },
        {
            key: 'toggleOrb',
            label: 'Show / hide cursor buddy',
            description: 'Hide or show the floating cursor companion.',
        },
        {
            key: 'toggleSpeech',
            label: 'Hands-free Speech Mode',
            description: 'Speak to Avi directly without opening the window.',
        },
        {
            key: 'toggleQuickChat',
            label: 'Orb quick-chat bubble',
            description: 'Open a compact speech-bubble prompt next to the orb.',
        },
    ];

    return (
        <>
            <SectionHeader
                title="Keyboard shortcuts"
                subtitle="Global hotkeys registered natively across your operating system. Click any shortcut to rebind."
            />
            <SurfaceGroup>
                {fields.map(({ key, label, description }) => {
                    const isRecording = recordingKey === key;
                    return (
                        <SettingRow
                            key={key}
                            title={label}
                            description={description}
                            control={
                                <div className="flex items-center gap-1.5">
                                    <button
                                        type="button"
                                        onClick={() => setRecordingKey(isRecording ? null : key)}
                                        className={`min-w-[116px] h-7 px-2.5 rounded-[6px] border flex items-center justify-center text-xs transition-colors cursor-pointer shadow-2xs ${
                                            isRecording
                                                ? 'border-[var(--avi-accent)] bg-[var(--avi-accent-soft)] text-[var(--avi-accent)] font-medium'
                                                : 'border-[var(--avi-border)] bg-[var(--avi-surface-solid)] hover:border-[var(--avi-border-strong)]'
                                        }`}
                                    >
                                        {isRecording ? (
                                            <span>Press keys...</span>
                                        ) : (
                                            <ShortcutKeycaps shortcut={settings.shortcuts[key]} />
                                        )}
                                    </button>
                                    {settings.shortcuts[key] !== DEFAULT_SHORTCUTS[key] && (
                                        <Button
                                            size="sm"
                                            variant="ghost"
                                            title="Reset to default"
                                            onClick={() =>
                                                void onPatch({
                                                    shortcuts: {
                                                        ...settings.shortcuts,
                                                        [key]: DEFAULT_SHORTCUTS[key],
                                                    },
                                                })
                                            }
                                            icon={<RotateCcw className="w-3.5 h-3.5" />}
                                        />
                                    )}
                                </div>
                            }
                        />
                    );
                })}
            </SurfaceGroup>
        </>
    );
};

export const VoiceSection = ({
    settings,
    voices,
    onPatch,
}: {
    settings: AppSettings;
    voices: string[];
    onPatch: (patch: Partial<AppSettings>) => Promise<void>;
}) => {
    const voiceOptions = [
        { value: '', label: 'System default' },
        ...voices.map((v) => ({ value: v, label: v })),
    ];

    return (
        <>
            <SectionHeader
                title="Voice"
                subtitle="Native Speech Mode, spoken responses, and system voice synthesis."
            />
            <SurfaceGroup>
                <ToggleRow
                    title="Enable voice input"
                    description="Allow Speech Mode and dictation from the menu bar, shortcut, or command bar."
                    checked={settings.voice.inputEnabled}
                    onChange={(inputEnabled) =>
                        void onPatch({ voice: { ...settings.voice, inputEnabled } })
                    }
                />
                <ToggleRow
                    title="Spoken responses"
                    description="Read Avi responses aloud using native OS speech synthesis."
                    checked={settings.voice.spokenResponses}
                    onChange={(spokenResponses) =>
                        void onPatch({ voice: { ...settings.voice, spokenResponses } })
                    }
                />
                <SettingRow
                    title="Language"
                    description="OS locale or BCP-47 tag (auto follows your system language)."
                    control={
                        <div className="flex items-center gap-1.5">
                            <Input
                                type="text"
                                value={settings.voice.language}
                                placeholder="auto"
                                onChange={(e) =>
                                    void onPatch({
                                        voice: { ...settings.voice, language: e.target.value },
                                    })
                                }
                                className="w-28"
                            />
                            {settings.voice.language.trim().toLowerCase() !== 'auto' && (
                                <Button
                                    size="sm"
                                    variant="ghost"
                                    onClick={() =>
                                        void onPatch({
                                            voice: { ...settings.voice, language: 'auto' },
                                        })
                                    }
                                >
                                    Auto
                                </Button>
                            )}
                        </div>
                    }
                />
                <SettingRow
                    title="System voice"
                    control={
                        <div className="flex items-center gap-2 flex-wrap justify-end">
                            <SelectMenu
                                value={settings.voice.voiceName ?? ''}
                                options={voiceOptions}
                                align="right"
                                className="w-44"
                                onChange={(val) =>
                                    void onPatch({
                                        voice: { ...settings.voice, voiceName: val || null },
                                    })
                                }
                            />
                            <Button
                                size="sm"
                                icon={<Volume2 className="w-3.5 h-3.5" />}
                                onClick={() =>
                                    void aviApi.speakResponse("Hey, I'm Avi, always within reach.")
                                }
                            >
                                Test
                            </Button>
                        </div>
                    }
                />
                <Slider
                    label="Speech rate"
                    value={settings.voice.rate}
                    min={0.6}
                    max={1.6}
                    step={0.05}
                    displayValue={`${settings.voice.rate.toFixed(2)}x`}
                    onChange={(rate) => void onPatch({ voice: { ...settings.voice, rate } })}
                />
            </SurfaceGroup>
        </>
    );
};
