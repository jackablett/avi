import {
    useCallback,
    useEffect,
    useRef,
    useState,
    type Dispatch,
    type SetStateAction,
} from 'react';
import { aviApi } from '@/api/client';
import type {
    AppStateKind,
    ChatMessage,
    PermissionPrompt,
    SteerMode,
    StreamEvent,
    ToolActivity,
    TurnUsage,
} from '@/api/types';
import { playSound } from '@/shared/sounds';
import { subscribeTauriEvent } from '@/shared/tauri-events';

interface UseCommandStreamOptions {
    soundEffects?: boolean;
    setActiveConvId: Dispatch<SetStateAction<string | null>>;
    setMessages: Dispatch<SetStateAction<ChatMessage[]>>;
    setErrorBanner: Dispatch<SetStateAction<string | null>>;
    onConversationUpdated: () => Promise<void>;
}

export const useCommandStream = ({
    soundEffects = true,
    setActiveConvId,
    setMessages,
    setErrorBanner,
    onConversationUpdated,
}: UseCommandStreamOptions) => {
    const [orbState, setOrbState] = useState<AppStateKind>('idle');
    const [activeTaskId, setActiveTaskId] = useState<string | null>(null);
    const [streamText, setStreamText] = useState('');
    const [streamThinking, setStreamThinking] = useState('');
    const [streamTools, setStreamTools] = useState<ToolActivity[]>([]);
    const [streamUsage, setStreamUsage] = useState<TurnUsage | null>(null);
    const [pendingPermission, setPendingPermission] = useState<PermissionPrompt | null>(null);
    const [activeSteerNotice, setActiveSteerNotice] = useState<{
        mode: SteerMode;
        text: string;
    } | null>(null);
    const soundRef = useRef(soundEffects);

    useEffect(() => {
        soundRef.current = soundEffects;
    }, [soundEffects]);

    const resetStream = useCallback(() => {
        setStreamText('');
        setStreamThinking('');
        setStreamTools([]);
        setStreamUsage(null);
        setPendingPermission(null);
        setActiveSteerNotice(null);
    }, []);

    const steerRun = useCallback(
        async (mode: SteerMode, text: string) => {
            if (!activeTaskId) return null;
            const trimmed = text.trim();
            if (mode !== 'cancel' && !trimmed) return null;
            try {
                const ack = await aviApi.steerActiveRun({
                    taskId: activeTaskId,
                    mode,
                    text: trimmed,
                });
                if (ack.accepted && mode !== 'cancel') {
                    setActiveSteerNotice({ mode, text: trimmed });
                }
                return ack;
            } catch (err) {
                setErrorBanner(err instanceof Error ? err.message : String(err));
                return null;
            }
        },
        [activeTaskId, setErrorBanner]
    );

    useEffect(() => {
        const unlistenSteer = subscribeTauriEvent<StreamEvent>('avi://steer-applied', (ev) => {
            if (ev.payload.type === 'steer_applied') {
                if (ev.payload.mode === 'cancel') {
                    setActiveSteerNotice(null);
                } else {
                    setActiveSteerNotice({
                        mode: ev.payload.mode,
                        text: ev.payload.text,
                    });
                }
            }
        });
        const unlistenStream = subscribeTauriEvent<StreamEvent>('avi://stream', (ev) => {
            const payload = ev.payload;
            switch (payload.type) {
                case 'started':
                    setActiveTaskId(payload.task_id);
                    setActiveConvId(payload.conversation_id);
                    setStreamText('');
                    setStreamThinking('');
                    setStreamTools([]);
                    setStreamUsage(null);
                    setPendingPermission(null);
                    setActiveSteerNotice(null);
                    setErrorBanner(null);
                    setOrbState('thinking');
                    break;
                case 'steer_applied':
                    setActiveSteerNotice({ mode: payload.mode, text: payload.text });
                    setStreamText('');
                    setStreamThinking('');
                    setStreamTools([]);
                    setOrbState('thinking');
                    void aviApi.getConversationMessages(payload.conversation_id).then(setMessages);
                    break;
                case 'state_changed':
                    setOrbState(payload.state);
                    break;
                case 'text_delta':
                    setStreamText((prev) => prev + payload.delta);
                    break;
                case 'thought_delta':
                    setStreamThinking((prev) => prev + payload.delta);
                    break;
                case 'tool_call':
                    setStreamTools((prev) => {
                        const idx = prev.findIndex((t) => t.id === payload.tool.id);
                        if (idx >= 0) {
                            const copy = [...prev];
                            copy[idx] = payload.tool;
                            return copy;
                        }
                        return [...prev, payload.tool];
                    });
                    break;
                case 'permission_request':
                    setPendingPermission(payload.prompt);
                    setOrbState('awaiting_approval');
                    playSound('prompt', soundRef.current);
                    break;
                case 'usage':
                    setStreamUsage(payload.usage);
                    break;
                case 'completed':
                    setMessages((prev) => {
                        const withoutDupes = prev.filter(
                            (m) =>
                                m.id !== payload.message.id &&
                                !(m.id.startsWith('local-') && m.conversationId === 'pending')
                        );
                        return [...withoutDupes, payload.message];
                    });
                    setActiveTaskId(null);
                    setPendingPermission(null);
                    setActiveSteerNotice(null);
                    setStreamText('');
                    setStreamThinking('');
                    setStreamTools([]);
                    setOrbState('completed');
                    playSound('success', soundRef.current);
                    void aviApi.getConversationMessages(payload.conversation_id).then(setMessages);
                    void onConversationUpdated();
                    window.setTimeout(() => setOrbState('idle'), 1800);
                    break;
                case 'cancelled':
                    setActiveTaskId(null);
                    setPendingPermission(null);
                    setActiveSteerNotice(null);
                    setOrbState('idle');
                    break;
                case 'error':
                    setActiveTaskId(null);
                    setPendingPermission(null);
                    setActiveSteerNotice(null);
                    setErrorBanner(payload.error);
                    setOrbState('error');
                    playSound('error', soundRef.current);
                    window.setTimeout(() => setOrbState('idle'), 2400);
                    break;
            }
        });
        return () => {
            unlistenSteer();
            unlistenStream();
        };
    }, [onConversationUpdated, setActiveConvId, setErrorBanner, setMessages]);

    return {
        orbState,
        activeTaskId,
        streamText,
        streamThinking,
        streamTools,
        streamUsage,
        pendingPermission,
        activeSteerNotice,
        setPendingPermission,
        resetStream,
        steerRun,
    };
};
