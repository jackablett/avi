import { aviApi } from '@/api/client';
import type { PermissionAuditStatus } from '@/api/types';
import { Badge } from '@/ui/controls/badge';
import { Button } from '@/ui/controls/button';
import { SettingRow, SurfaceGroup } from '@/ui/controls/section-card';

interface PermissionListProps {
    permissions: PermissionAuditStatus;
    onRefresh: (next: PermissionAuditStatus) => void;
    onNotice?: (message: string) => void;
}

export const PermissionList = ({ permissions, onRefresh, onNotice }: PermissionListProps) => {
    const handleRequest = async (kind: 'screen_recording' | 'accessibility', label: string) => {
        try {
            const granted = await aviApi.requestOsPermission(kind);
            const next = await aviApi.checkOsPermissions();
            onRefresh(next);
            if (!granted) {
                onNotice?.(
                    `${label} is not enabled yet. You can allow it in System Settings > Privacy & Security anytime.`
                );
            }
        } catch (err) {
            onNotice?.(err instanceof Error ? err.message : `Could not request ${label}.`);
        }
    };

    return (
        <SurfaceGroup>
            <SettingRow
                title="Screen Recording"
                description="Used only when you explicitly capture or annotate your screen."
                control={
                    permissions.screenRecording ? (
                        <Badge dot="success" className="px-2.5 py-1 text-xs">
                            Granted
                        </Badge>
                    ) : (
                        <Button
                            variant="primary"
                            size="sm"
                            onClick={() =>
                                void handleRequest('screen_recording', 'Screen Recording')
                            }
                        >
                            Allow
                        </Button>
                    )
                }
            />
            <SettingRow
                title="Accessibility"
                description="Optional for deeper window orchestration across applications."
                control={
                    permissions.accessibility ? (
                        <Badge dot="success" className="px-2.5 py-1 text-xs">
                            Granted
                        </Badge>
                    ) : (
                        <Button
                            variant="primary"
                            size="sm"
                            onClick={() => void handleRequest('accessibility', 'Accessibility')}
                        >
                            Allow
                        </Button>
                    )
                }
            />
            <SettingRow
                title="Local SQLite & OS Keychain"
                description={`History stays local; secrets live in ${permissions.platform} credential storage.`}
                control={
                    <Badge
                        dot={permissions.keychainAvailable ? 'success' : 'neutral'}
                        className="px-2.5 py-1 text-xs"
                    >
                        {permissions.keychainAvailable ? 'Active' : 'Unavailable'}
                    </Badge>
                }
            />
        </SurfaceGroup>
    );
};
