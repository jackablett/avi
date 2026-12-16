export const isMacPlatform = (platformName?: string | null): boolean => {
    if (platformName) {
        return platformName.toLowerCase().includes('mac') || platformName === 'darwin';
    }
    if (typeof navigator !== 'undefined') {
        const plat = navigator.platform || navigator.userAgent || '';
        return /mac|darwin/i.test(plat);
    }
    return false;
};

const KEY_DISPLAY_MAC: Record<string, string> = {
    space: 'Space',
    escape: 'Esc',
    esc: 'Esc',
    enter: '↩',
    return: '↩',
    backspace: '⌫',
    delete: '⌦',
    tab: '⇥',
    up: '↑',
    down: '↓',
    left: '←',
    right: '→',
    arrowup: '↑',
    arrowdown: '↓',
    arrowleft: '←',
    arrowright: '→',
};

const normalizeToken = (token: string): string => {
    const lower = token.trim().toLowerCase();
    if (lower === 'alt' || lower === 'option' || lower === 'opt' || lower === '⌥') {
        return 'Alt';
    }
    if (
        lower === 'super' ||
        lower === 'cmd' ||
        lower === 'command' ||
        lower === 'meta' ||
        lower === 'win' ||
        lower === '⌘'
    ) {
        return 'Super';
    }
    if (lower === 'control' || lower === 'ctrl' || lower === '⌃') {
        return 'Control';
    }
    if (lower === 'shift' || lower === '⇧') {
        return 'Shift';
    }
    if (lower === 'commandorcontrol' || lower === 'cmdorctrl') {
        return 'CommandOrControl';
    }
    if (lower.startsWith('key') && lower.length === 4) {
        return lower.slice(3).toUpperCase();
    }
    if (lower.startsWith('digit') && lower.length === 6) {
        return lower.slice(5);
    }
    if (lower.length === 1) {
        return lower.toUpperCase();
    }
    return token.trim();
};

export const formatShortcutParts = (raw: string, platformName?: string | null): string[] => {
    const mac = isMacPlatform(platformName);
    const cleaned = raw.trim();
    if (!cleaned) return [];

    return cleaned
        .split('+')
        .map((p) => normalizeToken(p))
        .filter(Boolean)
        .map((tok) => {
            switch (tok) {
                case 'Control':
                    return mac ? '⌃' : 'Ctrl';
                case 'Alt':
                    return mac ? '⌥' : 'Alt';
                case 'Shift':
                    return mac ? '⇧' : 'Shift';
                case 'Super':
                    return mac ? '⌘' : 'Win';
                case 'CommandOrControl':
                    return mac ? '⌘' : 'Ctrl';
                default: {
                    const lower = tok.toLowerCase();
                    if (mac && KEY_DISPLAY_MAC[lower]) {
                        return KEY_DISPLAY_MAC[lower];
                    }
                    return tok.length === 1 ? tok.toUpperCase() : tok;
                }
            }
        });
};

export const formatShortcutLabel = (raw: string, platformName?: string | null): string => {
    const parts = formatShortcutParts(raw, platformName);
    return isMacPlatform(platformName) ? parts.join(' ') : parts.join(' + ');
};

export const keyboardEventToShortcut = (ev: KeyboardEvent): string | null => {
    const modCodes = new Set([
        'ShiftLeft',
        'ShiftRight',
        'ControlLeft',
        'ControlRight',
        'AltLeft',
        'AltRight',
        'MetaLeft',
        'MetaRight',
    ]);
    if (modCodes.has(ev.code)) {
        return null;
    }

    const mods: string[] = [];
    if (ev.ctrlKey) mods.push('Control');
    if (ev.altKey) mods.push('Alt');
    if (ev.shiftKey) mods.push('Shift');
    if (ev.metaKey) mods.push('Super');

    if (mods.length === 0) {
        return null;
    }

    let keyPart = '';
    if (ev.code === 'Space') {
        keyPart = 'Space';
    } else if (ev.code.startsWith('Key') && ev.code.length === 4) {
        keyPart = ev.code.slice(3).toUpperCase();
    } else if (ev.code.startsWith('Digit') && ev.code.length === 6) {
        keyPart = ev.code.slice(5);
    } else if (ev.code.startsWith('F') && /^F\d{1,2}$/.test(ev.code)) {
        keyPart = ev.code;
    } else if (
        ['Minus', 'Equal', 'BracketLeft', 'BracketRight', 'Slash', 'Period', 'Comma'].includes(
            ev.code
        )
    ) {
        const map: Record<string, string> = {
            Minus: 'Minus',
            Equal: 'Equal',
            BracketLeft: 'BracketLeft',
            BracketRight: 'BracketRight',
            Slash: 'Slash',
            Period: 'Period',
            Comma: 'Comma',
        };
        keyPart = map[ev.code] ?? '';
    }

    if (!keyPart) {
        return null;
    }

    return [...mods, keyPart].join('+');
};
