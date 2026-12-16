import { useEffect, useLayoutEffect, useState } from 'react';
import {
    ACCENT_STORAGE_KEY,
    applyAccentTokens,
    readCachedAccent,
    readCachedTheme,
    THEME_STORAGE_KEY,
    writeCachedAppearance,
} from '@/shared/accent';
import type { ThemeMode } from '@/api/types';

export const useTheme = (
    theme: ThemeMode | undefined,
    isTransparent: boolean,
    accentColor?: string
): void => {
    const [cachedTheme, setCachedTheme] = useState<ThemeMode>(readCachedTheme);
    const [cachedAccent, setCachedAccent] = useState<string>(readCachedAccent);

    const resolvedTheme = theme ?? cachedTheme;
    const resolvedAccent = accentColor ?? cachedAccent;

    useEffect(() => {
        const onStorage = (ev: StorageEvent) => {
            if (ev.key === THEME_STORAGE_KEY) {
                setCachedTheme(readCachedTheme());
            } else if (ev.key === ACCENT_STORAGE_KEY) {
                setCachedAccent(readCachedAccent());
            }
        };
        window.addEventListener('storage', onStorage);
        return () => window.removeEventListener('storage', onStorage);
    }, []);

    useLayoutEffect(() => {
        const root = document.documentElement;
        root.classList.toggle('transparent-window', isTransparent);
        root.classList.toggle('opaque-window', !isTransparent);
        applyAccentTokens(root, resolvedAccent);

        const apply = (dark: boolean) => {
            const mode = dark ? 'dark' : 'light';
            root.setAttribute('data-theme', mode);
            root.style.colorScheme = mode;
        };

        if (resolvedTheme === 'dark') {
            apply(true);
            return;
        }
        if (resolvedTheme === 'light') {
            apply(false);
            return;
        }

        const media = window.matchMedia('(prefers-color-scheme: dark)');
        apply(media.matches);
        const handler = (e: MediaQueryListEvent) => apply(e.matches);
        media.addEventListener('change', handler);
        return () => media.removeEventListener('change', handler);
    }, [resolvedTheme, isTransparent, resolvedAccent]);

    useEffect(() => {
        writeCachedAppearance(theme, accentColor);
    }, [theme, accentColor]);
};
