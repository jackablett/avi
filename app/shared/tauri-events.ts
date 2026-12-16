import { listen, type EventCallback, type UnlistenFn } from '@tauri-apps/api/event';

export const subscribeTauriEvent = <T>(
    eventName: string,
    handler: EventCallback<T>
): (() => void) => {
    let disposed = false;
    let unlisten: UnlistenFn | null = null;
    void listen<T>(eventName, (ev) => {
        if (!disposed) {
            handler(ev);
        }
    }).then((fn) => {
        if (disposed) {
            fn();
        } else {
            unlisten = fn;
        }
    });
    return () => {
        disposed = true;
        unlisten?.();
        unlisten = null;
    };
};
