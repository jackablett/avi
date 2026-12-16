import { describe, expect, it, vi } from 'vitest';
import {
    applyAccentTokens,
    getStatePalette,
    normalizeHexColor,
    readCachedAccent,
    readCachedTheme,
    writeCachedAppearance,
} from '@/shared/accent';
import { getPixelAccessoryForDate, resolveSeasonalTheme } from '@/shared/seasonal-accessories';
import type { AppStateKind, ProviderView } from './types';

describe('avi domain contracts', () => {
    it('supports all seven orb lifecycle states', () => {
        const states: AppStateKind[] = [
            'idle',
            'listening',
            'thinking',
            'executing',
            'awaiting_approval',
            'completed',
            'error',
        ];
        expect(states).toHaveLength(7);
    });

    it('represents dynamic provider views without hardcoded model enums', () => {
        const view: ProviderView = {
            config: {
                id: 'custom',
                name: 'Custom',
                kind: 'open_ai_compatible',
                category: 'api_provider',
                enabled: true,
                baseUrl: 'https://example.com/v1',
                executablePath: null,
                defaultModel: 'dynamic-model-1',
                models: [
                    {
                        id: 'dynamic-model-1',
                        name: 'Dynamic Model 1',
                        contextWindow: 128000,
                        supportsVision: true,
                        supportsTools: true,
                    },
                ],
                extraArgs: [],
                customHeaders: {},
                envVars: {},
                useAcp: false,
                sandbox: false,
                requiresApiKey: true,
                createdAt: '2026-12-14T19:00:00Z',
                updatedAt: '2026-12-14T19:00:00Z',
            },
            capabilities: {
                streaming: true,
                vision: true,
                tools: true,
                sessions: false,
                modelDiscovery: true,
                permissions: false,
                workingDirectory: false,
            },
            hasSecret: true,
            status: {
                level: 'ready',
                message: 'Connected',
                version: null,
                resolvedPath: 'https://example.com/v1',
                authMethods: [],
            },
        };
        expect(view.config.models[0]?.id).toBe('dynamic-model-1');
    });

    it('derives dynamic orb palettes from custom accent color', () => {
        expect(normalizeHexColor('af52de')).toBe('#AF52DE');
        const blueIdle = getStatePalette('idle', '#0A84FF');
        const purpleIdle = getStatePalette('idle', '#AF52DE');
        expect(blueIdle.secondary).toBe('#0A84FF');
        expect(purpleIdle.secondary).toBe('#AF52DE');
        expect(purpleIdle.glow).not.toBe(blueIdle.glow);
    });

    it('resolves monthly and holiday pixel accessories dynamically', () => {
        expect(resolveSeasonalTheme(new Date(2026, 9, 31))).toBe('halloween');
        expect(resolveSeasonalTheme(new Date(2026, 11, 14))).toBe('christmas');
        expect(resolveSeasonalTheme(new Date(2026, 3, 5))).toBe('easter');
        expect(resolveSeasonalTheme(new Date(2026, 6, 15))).toBe('summer');
        const santa = getPixelAccessoryForDate(new Date(2026, 11, 14), '#AF52DE');
        expect(santa.anchor).toBe('hat');
        expect(santa.rows.length).toBeGreaterThan(4);
    });

    it('caches and restores theme mode and complete accent token palette', () => {
        const backing: Record<string, string> = {};
        const mockWindow = {
            localStorage: {
                getItem: (key: string) => backing[key] ?? null,
                setItem: (key: string, val: string) => {
                    backing[key] = val;
                },
            },
        };
        vi.stubGlobal('window', mockWindow);
        try {
            writeCachedAppearance('dark', '#af52de');
            expect(readCachedTheme()).toBe('dark');
            expect(readCachedAccent()).toBe('#AF52DE');

            const props: Record<string, string> = {};
            applyAccentTokens(
                {
                    style: {
                        setProperty: (key: string, val: string) => {
                            props[key] = val;
                        },
                    },
                } as HTMLElement,
                readCachedAccent()
            );
            expect(props['--avi-accent']).toBe('#AF52DE');
            expect(props['--avi-accent-strong']).toBeTruthy();
            expect(props['--avi-accent-fg']).toBe('#FFFFFF');
            expect(props['--avi-accent-soft']).toContain('175, 82, 222');
            expect(props['--avi-accent-glow']).toContain('175, 82, 222');
        } finally {
            vi.unstubAllGlobals();
        }
    });
});
