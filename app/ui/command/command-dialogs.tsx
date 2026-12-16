import type { AppUpdateInfo, ConversationSummary } from '@/api/types';
import { UpdateDialog } from '@/ui/components/update-dialog';
import { AlertDialog } from '@/ui/controls/alert-dialog';

export const CommandDialogs = ({
    accentColor,
    pendingDeleteChat,
    deletingChat,
    pendingClearAllChats,
    clearingAllChats,
    availableUpdate,
    onCancelDelete,
    onConfirmDelete,
    onCancelClearAll,
    onConfirmClearAll,
    onCloseUpdate,
    onSkipUpdateVersion,
}: {
    accentColor?: string;
    pendingDeleteChat: ConversationSummary | null;
    deletingChat: boolean;
    pendingClearAllChats: boolean;
    clearingAllChats: boolean;
    availableUpdate: AppUpdateInfo | null;
    onCancelDelete: () => void;
    onConfirmDelete: () => void;
    onCancelClearAll: () => void;
    onConfirmClearAll: () => void;
    onCloseUpdate: () => void;
    onSkipUpdateVersion: (version: string) => void;
}) => (
    <>
        <AlertDialog
            open={Boolean(pendingDeleteChat)}
            danger
            busy={deletingChat}
            accentColor={accentColor}
            title="Delete chat?"
            description={`Delete "${pendingDeleteChat?.title || 'Untitled chat'}" and all saved messages? This cannot be undone.`}
            confirmLabel={deletingChat ? 'Deleting...' : 'Delete chat'}
            onCancel={onCancelDelete}
            onConfirm={onConfirmDelete}
        />

        <AlertDialog
            open={pendingClearAllChats}
            danger
            busy={clearingAllChats}
            accentColor={accentColor}
            title="Clear all chats?"
            description="Delete all saved chats and messages? Settings, workspace, and API keys stay untouched."
            confirmLabel={clearingAllChats ? 'Clearing...' : 'Clear all chats'}
            onCancel={onCancelClearAll}
            onConfirm={onConfirmClearAll}
        />

        <UpdateDialog
            update={availableUpdate}
            accentColor={accentColor}
            onClose={onCloseUpdate}
            onSkipVersion={onSkipUpdateVersion}
        />
    </>
);
