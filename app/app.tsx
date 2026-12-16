import { Component, Suspense, lazy, type ReactNode } from 'react';
import { MotionConfig } from 'motion/react';
import { useTheme } from './hooks/use-theme';
import { AviSplash } from './ui/components/avi-splash';

const OrbWindow = lazy(() =>
    import('./windows/orb-window').then((m) => ({ default: m.OrbWindow }))
);
const CanvasWindow = lazy(() =>
    import('./windows/canvas-window').then((m) => ({ default: m.CanvasWindow }))
);
const CommandWindow = lazy(() =>
    import('./windows/command-window').then((m) => ({ default: m.CommandWindow }))
);
const SettingsWindow = lazy(() =>
    import('./windows/settings-window').then((m) => ({ default: m.SettingsWindow }))
);
const OnboardingWindow = lazy(() =>
    import('./windows/onboarding-window').then((m) => ({
        default: m.OnboardingWindow,
    }))
);
const QuickChatWindow = lazy(() =>
    import('./windows/quick-chat-window').then((m) => ({
        default: m.QuickChatWindow,
    }))
);

interface ErrorBoundaryState {
    errorMessage: string | null;
}

const isStaleChunkError = (message: string): boolean =>
    /Failed to fetch dynamically imported module|Importing a module script failed|Loading chunk/i.test(
        message
    );

class WindowErrorBoundary extends Component<{ children: ReactNode }, ErrorBoundaryState> {
    state: ErrorBoundaryState = { errorMessage: null };

    static getDerivedStateFromError(error: Error): ErrorBoundaryState {
        return { errorMessage: error.message || 'Unexpected render error' };
    }

    componentDidCatch(error: Error): void {
        if (!isStaleChunkError(error.message || '')) return;
        const url = new URL(window.location.href);
        if (url.searchParams.has('aviReloaded')) return;
        url.searchParams.set('aviReloaded', '1');
        window.location.replace(url.toString());
    }

    handleReload = (): void => {
        window.location.reload();
    };

    render() {
        if (this.state.errorMessage) {
            return (
                <div className="w-screen h-screen flex flex-col items-center justify-center p-6 text-center bg-[var(--avi-content-bg)] text-[var(--avi-text)] gap-3">
                    <div className="text-lg font-display font-semibold">avi.</div>
                    <div className="text-xs text-[var(--avi-text-secondary)] max-w-sm">
                        {this.state.errorMessage}
                    </div>
                    <button
                        type="button"
                        onClick={this.handleReload}
                        className="h-8 px-4 rounded-[8px] text-xs font-medium bg-[var(--avi-surface-elevated)] border border-[var(--avi-border)] text-[var(--avi-text)] hover:brightness-110 cursor-pointer"
                    >
                        Reload
                    </button>
                </div>
            );
        }
        return this.props.children;
    }
}

const renderWindow = (view: string) => {
    switch (view) {
        case 'orb':
            return <OrbWindow />;
        case 'canvas':
            return <CanvasWindow />;
        case 'settings':
            return <SettingsWindow />;
        case 'onboarding':
            return <OnboardingWindow />;
        case 'quick-chat':
            return <QuickChatWindow />;
        default:
            return <CommandWindow />;
    }
};

export const App = () => {
    const params = new URLSearchParams(window.location.search);
    const view = params.get('window') ?? 'command';
    const isOverlay = view === 'orb' || view === 'canvas' || view === 'quick-chat';

    useTheme(undefined, isOverlay, undefined);

    return (
        <MotionConfig reducedMotion="user">
            <WindowErrorBoundary>
                <Suspense
                    fallback={
                        isOverlay ? null : <AviSplash status="Starting avi." state="thinking" />
                    }
                >
                    {renderWindow(view)}
                </Suspense>
            </WindowErrorBoundary>
        </MotionConfig>
    );
};

export default App;
