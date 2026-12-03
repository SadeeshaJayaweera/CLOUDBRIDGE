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

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function invokeCommand<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args);
}

export async function getAppInfo(): Promise<AppInfo> {
  return invokeCommand<AppInfo>("get_app_info");
}
