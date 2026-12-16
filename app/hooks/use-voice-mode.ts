import { useCallback, useEffect, useRef, useState } from 'react';
import { aviApi } from '@/api/client';
import { subscribeTauriEvent } from '@/shared/tauri-events';

interface VoiceTranscriptEvent {
    text: string;
    continuous: boolean;
}

export type VoiceStatus = 'idle' | 'listening' | 'transcribing';

interface UseVoiceModeOptions {
    enabled: boolean;
    onTranscript: (text: string, autoSend: boolean) => void;
    onError?: (message: string) => void;
}

export const useVoiceMode = ({ enabled, onTranscript, onError }: UseVoiceModeOptions) => {
    const [listening, setListening] = useState(false);
    const [status, setStatus] = useState<VoiceStatus>('idle');
    const [audioLevel, setAudioLevel] = useState(0);
    const [partialTranscript, setPartialTranscript] = useState('');
    const onTranscriptRef = useRef(onTranscript);
    const onErrorRef = useRef(onError);

    onTranscriptRef.current = onTranscript;
    onErrorRef.current = onError;

    useEffect(() => {
        const unlisteners = [
            subscribeTauriEvent<boolean>('avi://voice-listening', (ev) => {
                setListening(ev.payload);
                if (ev.payload) {
                    setStatus('listening');
                    setPartialTranscript('');
                } else {
                    setAudioLevel(0);
                }
            }),
            subscribeTauriEvent<string>('avi://voice-status', (ev) => {
                if (ev.payload === 'transcribing') {
                    setStatus('transcribing');
                } else if (ev.payload === 'listening') {
                    setStatus('listening');
                    setPartialTranscript('');
                } else {
                    setStatus('idle');
                    setPartialTranscript('');
                }
            }),
            subscribeTauriEvent<number>('avi://voice-level', (ev) => {
                setAudioLevel(ev.payload);
            }),
            subscribeTauriEvent<string>('avi://voice-partial', (ev) => {
                setPartialTranscript(ev.payload);
            }),
            subscribeTauriEvent<VoiceTranscriptEvent>('avi://voice-transcript', (ev) => {
                setStatus('idle');
                setPartialTranscript('');
                const text = ev.payload.text.trim();
                if (text && !ev.payload.continuous) {
                    onTranscriptRef.current(text, false);
                }
            }),
            subscribeTauriEvent<string>('avi://voice-error', (ev) => {
                setListening(false);
                setStatus('idle');
                setAudioLevel(0);
                setPartialTranscript('');
                onErrorRef.current?.(ev.payload);
            }),
        ];

        return () => {
            for (const fn of unlisteners) fn();
        };
    }, []);

    const stop = useCallback(() => {
        setListening(false);
        setStatus('idle');
        setAudioLevel(0);
        setPartialTranscript('');
        void aviApi.stopVoiceCapture();
    }, []);

    const start = useCallback(
        (continuous = false) => {
            if (!enabled) {
                onErrorRef.current?.('Voice input is disabled in Settings > Voice.');
                return;
            }
            if (listening) {
                stop();
                return;
            }
            setStatus('listening');
            setPartialTranscript('');
            void aviApi.startVoiceCapture(continuous).catch((err) => {
                setListening(false);
                setStatus('idle');
                setPartialTranscript('');
                onErrorRef.current?.(err instanceof Error ? err.message : String(err));
            });
        },
        [enabled, listening, stop]
    );

    return {
        listening,
        status,
        audioLevel,
        partialTranscript,
        start,
        stop,
    };
};
