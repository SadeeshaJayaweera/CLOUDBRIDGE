export type AppRoute =
  | "dashboard"
  | "accounts"
  | "explorer"
  | "migrate"
  | "transfers"
  | "sync"
  | "conflicts"
  | "history"
  | "settings"
  | "diagnostics"
  | "security"
  | "about";

export interface NavItem {
  id: AppRoute;
  label: string;
  group: "core" | "operations" | "system";
  milestone: number;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "dashboard", label: "Dashboard", group: "core", milestone: 1 },
  { id: "accounts", label: "Cloud Accounts", group: "core", milestone: 2 },
  { id: "explorer", label: "Cloud Explorer", group: "core", milestone: 3 },
  { id: "migrate", label: "New Migration", group: "operations", milestone: 3 },
  { id: "transfers", label: "Active Transfers", group: "operations", milestone: 3 },
  { id: "sync", label: "Sync Manager", group: "operations", milestone: 4 },
  { id: "conflicts", label: "Conflicts", group: "operations", milestone: 4 },
  { id: "history", label: "Activity History", group: "operations", milestone: 1 },
  { id: "settings", label: "Settings", group: "system", milestone: 1 },
  { id: "diagnostics", label: "Diagnostics", group: "system", milestone: 4 },
  { id: "security", label: "Security & Privacy", group: "system", milestone: 1 },
  { id: "about", label: "About CloudBridge", group: "system", milestone: 1 },
];
