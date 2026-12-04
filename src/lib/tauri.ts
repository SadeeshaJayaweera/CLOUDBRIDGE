import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  name: string;
  version: string;
  tagline: string;
  platform: string;
}

export interface DashboardSummary {
  connectedAccounts: number;
  activeTransfers: number;
  completedMigrations: number;
  failedTransfers: number;
  totalBytesTransferred: number;
  activeSyncProfiles: number;
}

export interface ActivityLogEntry {
  id: string;
  category: string;
  action: string;
  message: string;
  severity: "info" | "warning" | "error";
  createdAt: string;
}

export interface RcloneStatus {
  available: boolean;
  version: string | null;
  binaryPath: string | null;
  error: string | null;
}

export type ProviderKind = "onedrive" | "gdrive" | "mega";

export interface ProviderCapabilities {
  provider: ProviderKind;
  displayName: string;
  supportsOauthPkce: boolean;
  supportsResumableUpload: boolean;
  supportsDeltaSync: boolean;
  supportsReliableModTime: boolean;
  supportsContentHash: boolean;
  supportsBidirectionalSync: boolean;
  limitations: string[];
}

export interface AccountRecord {
  id: string;
  provider: ProviderKind;
  displayName: string;
  accountIdentifier: string;
  status: "connected" | "expired" | "disconnected" | "error";
  credentialRef: string;
  lastValidatedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function invokeCommand<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args);
}

export async function getAppInfo(): Promise<AppInfo> {
  return invokeCommand<AppInfo>("get_app_info");
}

export async function getDashboardSummary(): Promise<DashboardSummary> {
  return invokeCommand<DashboardSummary>("get_dashboard_summary");
}

export async function listActivityLogs(limit = 25): Promise<ActivityLogEntry[]> {
  return invokeCommand<ActivityLogEntry[]>("list_activity_logs", { limit });
}

export async function getSetting(key: string): Promise<string | null> {
  return invokeCommand<string | null>("get_setting", { key });
}

export async function setSetting(key: string, value: string): Promise<void> {
  return invokeCommand<void>("set_setting", { key, value });
}

export async function checkRcloneStatus(): Promise<RcloneStatus> {
  return invokeCommand<RcloneStatus>("check_rclone_status");
}

export interface AccountDiagnostics {
  accountId: string;
  displayName: string;
  provider: string;
  accountIdentifier: string;
  status: string;
  rcloneRemoteValid: boolean;
  tokenPresent: boolean;
  oauthClientIdConfigured: boolean;
  rootListingOk: boolean;
  rootListingItemCount: number | null;
  rootListingError: string | null;
}

export interface DiagnosticsSnapshot {
  rclone: RcloneStatus;
  configMode: string;
  accounts: AccountDiagnostics[];
  recentLogs: ActivityLogEntry[];
}

export async function getDiagnostics(): Promise<DiagnosticsSnapshot> {
  return invokeCommand<DiagnosticsSnapshot>("get_diagnostics");
}

export async function listProviderCapabilities(): Promise<ProviderCapabilities[]> {
  return invokeCommand<ProviderCapabilities[]>("list_provider_capabilities");
}

export async function listAccounts(): Promise<AccountRecord[]> {
  return invokeCommand<AccountRecord[]>("list_accounts");
}

export function extractErrorMessage(err: unknown, fallback = "Unknown error"): string {
  if (err instanceof Error && err.message.trim().length > 0) return err.message;
  if (typeof err === "string" && err.trim().length > 0) return err;
  if (typeof err === "object" && err !== null) {
    if ("message" in err) {
      const msg = (err as { message?: unknown }).message;
      if (typeof msg === "string" && msg.trim().length > 0) return msg;
    }
    try {
      const serialized = JSON.stringify(err);
      if (serialized && serialized !== "{}") return serialized;
    } catch {
      // ignore circular error objects
    }
  }
  return err !== undefined && err !== null ? String(err) : fallback;
}

export async function connectOAuthAccount(
  provider: "onedrive" | "gdrive",
  clientId: string,
  clientSecret?: string
): Promise<AccountRecord> {
  return invokeCommand<AccountRecord>("connect_oauth_account", {
    provider,
    clientId,
    clientSecret: clientSecret?.trim() || null,
  });
}

export async function connectMegaAccount(email: string, password: string): Promise<AccountRecord> {
  return invokeCommand<AccountRecord>("connect_mega_account", { email, password });
}

export async function validateAccount(accountId: string): Promise<AccountRecord> {
  return invokeCommand<AccountRecord>("validate_account", { accountId });
}

export interface CloudItem {
  id: string;
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  modifiedAt: string | null;
  mimeType: string | null;
  hash: string | null;
}

export interface ListPage {
  items: CloudItem[];
  nextCursor: string | null;
}

export async function disconnectAccount(accountId: string): Promise<void> {
  return invokeCommand<void>("disconnect_account", { accountId });
}

export async function browseCloudFolder(
  accountId: string,
  folderPath: string,
  cursor?: string
): Promise<ListPage> {
  return invokeCommand<ListPage>("browse_cloud_folder", {
    accountId,
    folderPath,
    cursor: cursor ?? null,
  });
}

export type MigrationConflictPolicy = "skip" | "replace" | "keep_both";

export interface MigrationPlanRequest {
  sourceAccountId: string;
  sourcePath: string;
  destinationAccountId: string;
  destinationPath: string;
  conflictPolicy: MigrationConflictPolicy;
}

export interface PlannedTransferItem {
  name: string;
  relativePath: string;
  sizeBytes: number;
  existsAtDestination: boolean;
}

export interface MigrationPlanPreview {
  totalFiles: number;
  totalBytes: number;
  existingDestinationCount: number;
  conflictPolicy: MigrationConflictPolicy;
  items: PlannedTransferItem[];
  warnings: string[];
  relayNotice: string;
}

export async function createCloudFolder(
  accountId: string,
  folderPath: string
): Promise<CloudItem> {
  return invokeCommand<CloudItem>("create_cloud_folder", { accountId, folderPath });
}

export interface TransferRecord {
  id: string;
  sourceAccountId: string;
  destinationAccountId: string;
  sourcePath: string;
  destinationPath: string;
  conflictPolicy: MigrationConflictPolicy;
  status: "queued" | "running" | "paused" | "completed" | "partial" | "failed" | "cancelled";
  totalFiles: number;
  completedFiles: number;
  failedFiles: number;
  totalBytes: number;
  transferredBytes: number;
  errorMessage: string | null;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
}

export async function planMigration(
  request: MigrationPlanRequest
): Promise<MigrationPlanPreview> {
  return invokeCommand<MigrationPlanPreview>("plan_migration", { request });
}

export async function startMigration(request: MigrationPlanRequest): Promise<TransferRecord> {
  return invokeCommand<TransferRecord>("start_migration", { request });
}

export async function listTransfers(): Promise<TransferRecord[]> {
  return invokeCommand<TransferRecord[]>("list_transfers");
}

export async function pauseTransfer(transferId: string): Promise<void> {
  return invokeCommand<void>("pause_transfer", { transferId });
}

export async function resumeTransfer(transferId: string): Promise<TransferRecord> {
  return invokeCommand<TransferRecord>("resume_transfer", { transferId });
}

export interface VerificationReport {
  transferId: string;
  mode: "checksum_and_size" | "size_only";
  passed: boolean;
  summary: string;
  details: string | null;
}

export interface MigrationReport {
  transfer: TransferRecord;
  markdown: string;
}

export async function cancelTransfer(transferId: string): Promise<void> {
  return invokeCommand<void>("cancel_transfer", { transferId });
}

export async function verifyTransferIntegrity(transferId: string): Promise<VerificationReport> {
  return invokeCommand<VerificationReport>("verify_transfer_integrity", { transferId });
}

export type SyncMode = "one_way" | "incremental" | "bidirectional";
export type SyncConflictPolicy = "keep_source" | "keep_destination" | "keep_both" | "ask_user";

export interface SyncProfileRecord {
  id: string;
  name: string;
  sourceAccountId: string;
  destinationAccountId: string;
  sourcePath: string;
  destinationPath: string;
  mode: SyncMode;
  conflictPolicy: SyncConflictPolicy;
  scheduleCron: string | null;
  enabled: boolean;
  lastRunAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ConflictRecord {
  id: string;
  profileId: string;
  syncRunId: string | null;
  relativePath: string;
  reason: string;
  resolutionStatus: string;
  createdAt: string;
  resolvedAt: string | null;
}

export async function exportMigrationReport(transferId: string): Promise<MigrationReport> {
  return invokeCommand<MigrationReport>("export_migration_report", { transferId });
}

export async function createSyncProfile(request: {
  name: string;
  sourceAccountId: string;
  destinationAccountId: string;
  sourcePath: string;
  destinationPath: string;
  mode: SyncMode;
  conflictPolicy?: SyncConflictPolicy;
  scheduleCron?: string | null;
}): Promise<SyncProfileRecord> {
  return invokeCommand<SyncProfileRecord>("create_sync_profile", { request });
}

export async function listSyncProfiles(): Promise<SyncProfileRecord[]> {
  return invokeCommand<SyncProfileRecord[]>("list_sync_profiles");
}

export async function setSyncProfileEnabled(profileId: string, enabled: boolean): Promise<void> {
  return invokeCommand<void>("set_sync_profile_enabled", { profileId, enabled });
}

export interface SyncDryRunPreview {
  profileId: string;
  newCount: number;
  modifiedCount: number;
  deletedCount: number;
  conflictCount: number;
  deletionProtectionNotice: string;
}

export interface SyncRunRecord {
  id: string;
  profileId: string;
  status: string;
  filesAdded: number;
  filesUpdated: number;
  conflictsDetected: number;
  errorMessage: string | null;
  startedAt: string;
  completedAt: string | null;
}

export async function runSyncProfile(profileId: string): Promise<void> {
  return invokeCommand<void>("run_sync_profile", { profileId });
}

export async function previewSyncProfile(profileId: string): Promise<SyncDryRunPreview> {
  return invokeCommand<SyncDryRunPreview>("preview_sync_profile", { profileId });
}

export async function listSyncRuns(profileId: string): Promise<SyncRunRecord[]> {
  return invokeCommand<SyncRunRecord[]>("list_sync_runs", { profileId });
}

export async function listConflicts(onlyPending = true): Promise<ConflictRecord[]> {
  return invokeCommand<ConflictRecord[]>("list_conflicts", { onlyPending });
}

export async function resolveConflict(
  conflictId: string,
  policy: "keep_source" | "keep_destination" | "keep_both" | "dismissed"
): Promise<void> {
  return invokeCommand<void>("resolve_conflict", { conflictId, policy });
}
