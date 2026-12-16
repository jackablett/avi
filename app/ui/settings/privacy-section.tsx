import { Lock } from 'lucide-react';
import type { AppSettings, AuditLogEntry, ExecutionMode, PermissionAuditStatus } from '@/api/types';
import { PermissionList } from '@/ui/components/permission-list';
import {
    SectionHeader,
    SettingRow,
    SurfaceCard,
    SurfaceGroup,
    ToggleRow,
} from '@/ui/controls/section-card';
import { SelectMenu } from '@/ui/controls/select-menu';

const TRUST_MODES = [
    { value: 'auto', label: 'Auto (Safe & Workspace Actions)' },
    { value: 'accept_edits', label: 'Accept edits (Ask destructive)' },
    { value: 'default', label: 'Standard (Confirm deletes & force ops)' },
    { value: 'plan', label: 'Read-only (Plan before writes)' },
];

const INVARIANTS = [
    'SSH keys, .env files, cloud credentials, keychains, and browser cookies are always blocked.',
    'Startup scripts, OS system folders, and background service registration are read-only.',
    'Private localhost/LAN URLs and shell pipes (curl | sh) are blocked even in Auto mode.',
    'Password managers and System Settings are protected from automated desktop typing and clicks.',
];

export const PrivacySection = ({
    settings,
    permissions,
    auditLog,
    onPatch,
    onUpdatePermissions,
    onNotice,
}: {
    settings: AppSettings;
    permissions: PermissionAuditStatus | null;
    auditLog: AuditLogEntry[];
    onPatch: (patch: Partial<AppSettings>) => Promise<void>;
    onUpdatePermissions: (next: PermissionAuditStatus) => void;
    onNotice: (msg: string) => void;
}) => (
    <>
        <SectionHeader
            title="Trust & safety"
            subtitle="Strict invariant rules, permission policy, OS access, and redacted local audit trail."
        />

        <SurfaceGroup>
            <SettingRow
                title="Execution trust mode"
                description="Safe read-only commands and desktop drawing run without prompts; invariants stay active in every mode."
                control={
                    <SelectMenu
                        value={settings.executionMode}
                        options={TRUST_MODES}
                        onChange={(val) => void onPatch({ executionMode: val as ExecutionMode })}
                    />
                }
            />
            <ToggleRow
                title="Allow explicit screen context"
                description="Capture the active display only when requested by you or an active command."
                checked={settings.privacy.allowScreenContext}
                onChange={(allowScreenContext) =>
                    void onPatch({ privacy: { ...settings.privacy, allowScreenContext } })
                }
            />
            <ToggleRow
                title="Allow clipboard attachment"
                description="Enable attaching clipboard text cleanly to prompts."
                checked={settings.privacy.allowClipboardContext}
                onChange={(allowClipboardContext) =>
                    void onPatch({ privacy: { ...settings.privacy, allowClipboardContext } })
                }
            />
            <ToggleRow
                title="Allow desktop companion orchestration"
                description="Allow Generative UI cards, screen callouts, and safe cursor automation."
                checked={settings.privacy.allowWindowOrchestration}
                onChange={(allowWindowOrchestration) =>
                    void onPatch({
                        privacy: { ...settings.privacy, allowWindowOrchestration },
                    })
                }
            />
        </SurfaceGroup>

        {permissions && (
            <PermissionList
                permissions={permissions}
                onRefresh={onUpdatePermissions}
                onNotice={onNotice}
            />
        )}

        <SurfaceCard>
            <div className="flex items-center gap-2 text-xs font-semibold mb-2.5 text-[var(--avi-text)]">
                <Lock className="w-3.5 h-3.5 text-[var(--avi-text-secondary)]" />
                <span>Always-enforced safety invariants</span>
            </div>
            <ul className="flex flex-col gap-2 text-[11.5px] text-[var(--avi-text-secondary)] leading-relaxed">
                {INVARIANTS.map((rule) => (
                    <li key={rule} className="flex items-start gap-2.5">
                        <span className="w-1 h-1 rounded-[1px] bg-[var(--avi-text-muted)] mt-[7px] shrink-0" />
                        <span>{rule}</span>
                    </li>
                ))}
            </ul>
        </SurfaceCard>

        <SurfaceCard className="mb-0">
            <div className="text-xs font-semibold mb-2.5 text-[var(--avi-text)]">
                Recent activity log
            </div>
            <div className="flex flex-col max-h-52 overflow-y-auto avi-scroll divide-y divide-[var(--avi-border)]">
                {auditLog.length === 0 && (
                    <div className="text-xs text-[var(--avi-text-muted)] py-1">No activity yet</div>
                )}
                {auditLog.map((entry) => (
                    <div
                        key={entry.id}
                        className="flex items-center justify-between gap-3 py-2 text-xs min-w-0"
                    >
                        <div className="flex items-center gap-2.5 min-w-0 flex-1">
                            <span className="px-2 py-0.5 rounded-[5px] bg-[var(--avi-surface-hover)] text-[10.5px] font-medium text-[var(--avi-text-secondary)] capitalize shrink-0">
                                {entry.category}
                            </span>
                            <span
                                title={entry.summary}
                                className="text-[var(--avi-text)] truncate min-w-0"
                            >
                                {entry.summary}
                            </span>
                        </div>
                        <span className="text-[11px] text-[var(--avi-text-muted)] tabular-nums shrink-0">
                            {new Date(entry.createdAt).toLocaleTimeString([], {
                                hour: '2-digit',
                                minute: '2-digit',
                                second: '2-digit',
                            })}
                        </span>
                    </div>
                ))}
            </div>
        </SurfaceCard>
    </>
);
