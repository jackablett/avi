import type { AppStateKind, ThemeMode } from '@/api/types';

export const DEFAULT_ACCENT_COLOR = '#0A84FF';
export const THEME_STORAGE_KEY = 'avi.theme';
export const ACCENT_STORAGE_KEY = 'avi.accentColor';

export const readCachedTheme = (): ThemeMode => {
    try {
        const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
        if (stored === 'light' || stored === 'dark' || stored === 'system') {
            return stored;
        }
    } catch {}
    return 'system';
};

export const readCachedAccent = (): string => {
    try {
        const stored = window.localStorage.getItem(ACCENT_STORAGE_KEY);
        if (stored && /^#?([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(stored.trim())) {
            return normalizeHexColor(stored);
        }
    } catch {}
    return DEFAULT_ACCENT_COLOR;
};

export const writeCachedAppearance = (theme?: ThemeMode, accentColor?: string): void => {
    try {
        if (theme) {
            window.localStorage.setItem(THEME_STORAGE_KEY, theme);
        }
        if (accentColor) {
            window.localStorage.setItem(ACCENT_STORAGE_KEY, normalizeHexColor(accentColor));
        }
    } catch {}
};

export interface AccentPreset {
    name: string;
    hex: string;
}

export const ACCENT_PRESETS: AccentPreset[] = [
    { name: 'Blue', hex: '#0A84FF' },
    { name: 'Purple', hex: '#AF52DE' },
    { name: 'Indigo', hex: '#5856D6' },
    { name: 'Teal', hex: '#30B0C7' },
    { name: 'Mint', hex: '#00C7BE' },
    { name: 'Pink', hex: '#FF2D55' },
    { name: 'Amber', hex: '#FF9F0A' },
    { name: 'Graphite', hex: '#8E8E93' },
];

export const normalizeHexColor = (value?: string | null): string => {
    if (!value) return DEFAULT_ACCENT_COLOR;
    const trimmed = value.trim();
    const six = /^#?([0-9a-fA-F]{6})$/.exec(trimmed);
    if (six?.[1]) return `#${six[1].toUpperCase()}`;
    const three = /^#?([0-9a-fA-F]{3})$/.exec(trimmed);
    if (three?.[1]) {
        const [r, g, b] = three[1].split('');
        return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
    }
    return DEFAULT_ACCENT_COLOR;
};

const parseRgb = (hex: string): [number, number, number] => {
    const norm = normalizeHexColor(hex);
    return [
        parseInt(norm.slice(1, 3), 16),
        parseInt(norm.slice(3, 5), 16),
        parseInt(norm.slice(5, 7), 16),
    ];
};

const toHex = (r: number, g: number, b: number): string => {
    const clamp = (n: number) =>
        Math.min(255, Math.max(0, Math.round(n)))
            .toString(16)
            .padStart(2, '0')
            .toUpperCase();
    return `#${clamp(r)}${clamp(g)}${clamp(b)}`;
};

export const hexToRgba = (hex: string, alpha: number): string => {
    const [r, g, b] = parseRgb(hex);
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
};

export const mixHex = (hexA: string, hexB: string, ratioB: number): string => {
    const [r1, g1, b1] = parseRgb(hexA);
    const [r2, g2, b2] = parseRgb(hexB);
    const t = Math.min(1, Math.max(0, ratioB));
    return toHex(r1 + (r2 - r1) * t, g1 + (g2 - g1) * t, b1 + (b2 - b1) * t);
};

export const accentForeground = (hex: string): string => {
    const [r, g, b] = parseRgb(hex);
    const luminance = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
    return luminance > 0.68 ? '#111114' : '#FFFFFF';
};

export const applyAccentTokens = (root: HTMLElement, accentColor?: string | null): void => {
    const hex = normalizeHexColor(accentColor);
    root.style.setProperty('--avi-accent', hex);
    root.style.setProperty('--avi-accent-strong', mixHex(hex, '#FFFFFF', 0.18));
    root.style.setProperty('--avi-accent-fg', accentForeground(hex));
    root.style.setProperty('--avi-accent-soft', hexToRgba(hex, 0.13));
    root.style.setProperty('--avi-accent-glow', hexToRgba(hex, 0.28));
};

export interface StatePalette {
    core: string;
    secondary: string;
    glow: string;
    ring: string;
}

export const getStatePalette = (state: AppStateKind, accentColor?: string | null): StatePalette => {
    const base = normalizeHexColor(accentColor);

    switch (state) {
        case 'idle':
            return {
                core: mixHex(base, '#FFFFFF', 0.44),
                secondary: base,
                glow: hexToRgba(base, 0.25),
                ring: hexToRgba(base, 0.48),
            };
        case 'listening':
            return {
                core: mixHex(base, '#FFFFFF', 0.56),
                secondary: mixHex(base, '#000000', 0.08),
                glow: hexToRgba(base, 0.38),
                ring: hexToRgba(base, 0.74),
            };
        case 'thinking': {
            const shifted = mixHex(base, '#8B5CF6', 0.38);
            return {
                core: mixHex(shifted, '#FFFFFF', 0.48),
                secondary: shifted,
                glow: hexToRgba(shifted, 0.32),
                ring: hexToRgba(shifted, 0.62),
            };
        }
        case 'executing':
            return {
                core: mixHex(base, '#FFFFFF', 0.5),
                secondary: base,
                glow: hexToRgba(base, 0.36),
                ring: hexToRgba(base, 0.74),
            };
        case 'awaiting_approval':
            return {
                core: '#FFD60A',
                secondary: '#FF9F0A',
                glow: 'rgba(255, 159, 10, 0.34)',
                ring: 'rgba(255, 159, 10, 0.75)',
            };
        case 'completed':
            return {
                core: '#6EE7B7',
                secondary: '#30D158',
                glow: 'rgba(48, 209, 88, 0.32)',
                ring: 'rgba(48, 209, 88, 0.68)',
            };
        case 'error':
            return {
                core: '#FF8A80',
                secondary: '#FF453A',
                glow: 'rgba(255, 69, 58, 0.34)',
                ring: 'rgba(255, 69, 58, 0.72)',
            };
    }
};
