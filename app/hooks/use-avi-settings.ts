import { useCallback, useEffect, useRef, useState } from 'react';
import { aviApi } from '@/api/client';
import { subscribeTauriEvent } from '@/shared/tauri-events';
import type { AppSettings, AppUpdateInfo } from '@/api/types';

const SETTINGS_TIMEOUT_MS = 3000;
const SETTINGS_MAX_ATTEMPTS = 3;
const SETTINGS_RETRY_DELAY_MS = 250;

const withTimeout = <T>(promise: Promise<T>, ms: number, label: string): Promise<T> =>
    new Promise<T>((resolve, reject) => {
        const timer = window.setTimeout(() => {
            reject(new Error(`${label} timed out after ${ms}ms`));
        }, ms);
        promise.then(
            (value) => {
                window.clearTimeout(timer);
                resolve(value);
            },
            (err) => {
                window.clearTimeout(timer);
                reject(err);
            }
        );
    });

export const useAviSettings = () => {
    const [settings, setSettings] = useState<AppSettings | null>(null);
    const [settingsLoaded, setSettingsLoaded] = useState(false);
    const [settingsError, setSettingsError] = useState<string | null>(null);
    const [availableUpdate, setAvailableUpdate] = useState<AppUpdateInfo | null>(null);
    const mountedRef = useRef(true);
    const retryTimerRef = useRef<number | null>(null);

    const clearRetryTimer = useCallback(() => {
        if (retryTimerRef.current !== null) {
            window.clearTimeout(retryTimerRef.current);
            retryTimerRef.current = null;
        }
    }, []);

    const refreshSettings = useCallback(async () => {
        let lastError: string | null = null;
        for (let attempt = 1; attempt <= SETTINGS_MAX_ATTEMPTS; attempt += 1) {
            if (!mountedRef.current) return null;
            try {
                const next = await withTimeout(
                    aviApi.getSettings(),
                    SETTINGS_TIMEOUT_MS,
                    'Loading settings'
                );
                if (!mountedRef.current) return null;
                setSettings(next);
                setSettingsError(null);
                setSettingsLoaded(true);
                return next;
            } catch (err) {
                lastError = err instanceof Error ? err.message : String(err);
                if (attempt < SETTINGS_MAX_ATTEMPTS && mountedRef.current) {
                    await new Promise<void>((resolve) => {
                        clearRetryTimer();
                        retryTimerRef.current = window.setTimeout(() => {
                            retryTimerRef.current = null;
                            resolve();
                        }, SETTINGS_RETRY_DELAY_MS * attempt);
                    });
                }
            }
        }
        if (mountedRef.current) {
            setSettingsError(lastError ?? 'Unable to load settings.');
            setSettingsLoaded(true);
        }
        return null;
    }, [clearRetryTimer]);

    useEffect(() => {
        mountedRef.current = true;
        void refreshSettings();
        void aviApi
            .getAppUpdateState()
            .then((info) => {
                if (mountedRef.current && info.updateAvailable) {
                    setAvailableUpdate(info);
                }
            })
            .catch(() => {});
        const unlistenSettings = subscribeTauriEvent<AppSettings>(
            'avi://settings-updated',
            (ev) => {
                if (!mountedRef.current) return;
                setSettings(ev.payload);
                setSettingsError(null);
                setSettingsLoaded(true);
            }
        );
        const unlistenUpdate = subscribeTauriEvent<AppUpdateInfo>(
            'avi://update-available',
            (ev) => {
                if (mountedRef.current && ev.payload.updateAvailable) {
                    setAvailableUpdate(ev.payload);
                }
            }
        );
        return () => {
            mountedRef.current = false;
            clearRetryTimer();
            unlistenSettings();
            unlistenUpdate();
        };
    }, [clearRetryTimer, refreshSettings]);

    const patchSettings = useCallback(
        async (patch: Partial<AppSettings>) => {
            if (!settings) return null;
            const optimistic = { ...settings, ...patch };
            setSettings(optimistic);
            const saved = await aviApi.saveSettings(optimistic);
            setSettings(saved);
            return saved;
        },
        [settings]
    );

    return {
        settings,
        settingsLoaded,
        settingsError,
        setSettings,
        refreshSettings,
        patchSettings,
        availableUpdate,
        setAvailableUpdate,
    };
};
