export type AviSoundKind = 'success' | 'launch' | 'prompt' | 'listen' | 'pop' | 'error';

interface AudioWindow extends Window {
    webkitAudioContext?: typeof AudioContext;
}

interface ToneNote {
    freq: number;
    delay: number;
    duration: number;
    gain: number;
    harmonicGain?: number;
}

const SOUND_PATTERNS: Record<AviSoundKind, readonly ToneNote[]> = {
    success: [
        { freq: 523.25, delay: 0, duration: 0.14, gain: 0.042, harmonicGain: 0.012 },
        { freq: 783.99, delay: 0.068, duration: 0.24, gain: 0.048, harmonicGain: 0.014 },
    ],
    launch: [
        { freq: 523.25, delay: 0, duration: 0.16, gain: 0.038, harmonicGain: 0.012 },
        { freq: 659.25, delay: 0.055, duration: 0.18, gain: 0.04, harmonicGain: 0.012 },
        { freq: 783.99, delay: 0.11, duration: 0.3, gain: 0.046, harmonicGain: 0.015 },
    ],
    prompt: [
        { freq: 659.25, delay: 0, duration: 0.11, gain: 0.036, harmonicGain: 0.008 },
        { freq: 880.0, delay: 0.075, duration: 0.16, gain: 0.034, harmonicGain: 0.008 },
    ],
    listen: [{ freq: 698.46, delay: 0, duration: 0.09, gain: 0.028, harmonicGain: 0.006 }],
    pop: [
        { freq: 440.0, delay: 0, duration: 0.055, gain: 0.022 },
        { freq: 587.33, delay: 0.028, duration: 0.08, gain: 0.024 },
    ],
    error: [
        { freq: 349.23, delay: 0, duration: 0.12, gain: 0.036 },
        { freq: 261.63, delay: 0.075, duration: 0.2, gain: 0.038 },
    ],
};

let sharedCtx: AudioContext | null = null;

const getAudioContext = (): AudioContext | null => {
    if (typeof window === 'undefined') return null;
    if (sharedCtx && sharedCtx.state !== 'closed') {
        return sharedCtx;
    }
    const win = window as AudioWindow;
    const Ctor = window.AudioContext ?? win.webkitAudioContext;
    if (!Ctor) return null;
    try {
        sharedCtx = new Ctor();
        return sharedCtx;
    } catch {
        return null;
    }
};

export const playSound = (kind: AviSoundKind, enabled = true): void => {
    if (!enabled) return;
    const ctx = getAudioContext();
    if (!ctx) return;

    const scheduleNotes = () => {
        const now = ctx.currentTime + 0.005;
        const notes = SOUND_PATTERNS[kind];
        for (const note of notes) {
            const start = now + note.delay;
            const stop = start + note.duration;

            const osc = ctx.createOscillator();
            const env = ctx.createGain();
            osc.type = 'sine';
            osc.frequency.setValueAtTime(note.freq, start);

            env.gain.setValueAtTime(0.0001, start);
            env.gain.exponentialRampToValueAtTime(note.gain, start + 0.01);
            env.gain.exponentialRampToValueAtTime(0.0001, stop);

            osc.connect(env);
            env.connect(ctx.destination);
            osc.start(start);
            osc.stop(stop + 0.02);

            if (note.harmonicGain) {
                const overtone = ctx.createOscillator();
                const overEnv = ctx.createGain();
                overtone.type = 'sine';
                overtone.frequency.setValueAtTime(note.freq * 2, start);

                overEnv.gain.setValueAtTime(0.0001, start);
                overEnv.gain.exponentialRampToValueAtTime(note.harmonicGain, start + 0.008);
                overEnv.gain.exponentialRampToValueAtTime(0.0001, stop * 0.99);

                overtone.connect(overEnv);
                overEnv.connect(ctx.destination);
                overtone.start(start);
                overtone.stop(stop + 0.02);
            }
        }
    };

    if (ctx.state === 'suspended') {
        void ctx
            .resume()
            .then(scheduleNotes)
            .catch(() => {});
        return;
    }
    scheduleNotes();
};
