import { useEffect, useState } from "react";
import { AppShell } from "@/components/layout/AppShell";
import { ThemeToggle } from "@/components/layout/ThemeToggle";
import { ConnectedAccountsView } from "@/features/accounts/ConnectedAccountsView";
import { DashboardView } from "@/features/dashboard/DashboardView";
import { CloudExplorerView } from "@/features/explorer/CloudExplorerView";
import { DiagnosticsView } from "@/features/diagnostics/DiagnosticsView";
import { ActivityHistoryView } from "@/features/history/ActivityHistoryView";
import { MigrationWizardView } from "@/features/migration/MigrationWizardView";
import { SettingsView } from "@/features/settings/SettingsView";
import { ConflictsView } from "@/features/sync/ConflictsView";
import { SyncManagerView } from "@/features/sync/SyncManagerView";
import { AboutView } from "@/features/system/AboutView";
import { PlannedFeatureView } from "@/features/system/PlannedFeatureView";
import { SecurityPrivacyView } from "@/features/system/SecurityPrivacyView";
import { ActiveTransfersView } from "@/features/transfers/ActiveTransfersView";
import { useTheme, type ThemePreference } from "@/hooks/useTheme";
import {
  cancelTransfer,
  connectMegaAccount,
  connectOAuthAccount,
  createSyncProfile,
  disconnectAccount,
  getAppInfo,
  getDashboardSummary,
  getSetting,
  isTauriRuntime,
  listAccounts,
  listActivityLogs,
  listConflicts,
  listProviderCapabilities,
  listSyncProfiles,
  listTransfers,
  pauseTransfer,
  resolveConflict,
  resumeTransfer,
  runSyncProfile,
  setSetting,
  setSyncProfileEnabled,
  validateAccount,
  type AccountRecord,
  type ActivityLogEntry,
  type AppInfo,
  type ConflictRecord,
  type DashboardSummary,
  type ProviderCapabilities,
  type SyncProfileRecord,
  type TransferRecord,
} from "@/lib/tauri";
import { NAV_ITEMS, type AppRoute } from "@/types/navigation";

const EMPTY_SUMMARY: DashboardSummary = {
  connectedAccounts: 0,
  activeTransfers: 0,
  completedMigrations: 0,
  failedTransfers: 0,
  totalBytesTransferred: 0,
  activeSyncProfiles: 0,
};

export default function App() {
  const [activeRoute, setActiveRoute] = useState<AppRoute>("dashboard");
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [summary, setSummary] = useState<DashboardSummary>(EMPTY_SUMMARY);
  const [activities, setActivities] = useState<ActivityLogEntry[]>([]);
  const [accounts, setAccounts] = useState<AccountRecord[]>([]);
  const [capabilities, setCapabilities] = useState<ProviderCapabilities[]>([]);
  const [transfers, setTransfers] = useState<TransferRecord[]>([]);
  const [syncProfiles, setSyncProfiles] = useState<SyncProfileRecord[]>([]);
  const [conflicts, setConflicts] = useState<ConflictRecord[]>([]);
  const { preference, setTheme } = useTheme();

  async function refreshAccountData() {
    if (!isTauriRuntime()) return;
    const [nextSummary, nextActivities, nextAccounts, nextTransfers, nextSync, nextConflicts] =
      await Promise.all([
        getDashboardSummary(),
        listActivityLogs(25),
        listAccounts(),
        listTransfers(),
        listSyncProfiles(),
        listConflicts(true),
      ]);
    setSummary(nextSummary);
    setActivities(nextActivities);
    setAccounts(nextAccounts);
    setTransfers(nextTransfers);
    setSyncProfiles(nextSync);
    setConflicts(nextConflicts);
  }

  useEffect(() => {
    if (!isTauriRuntime()) return;

    void getAppInfo()
      .then(setAppInfo)
      .catch(() => setAppInfo(null));

    void getDashboardSummary()
      .then(setSummary)
      .catch(() => setSummary(EMPTY_SUMMARY));

    void listActivityLogs(25)
      .then(setActivities)
      .catch(() => setActivities([]));

    void listAccounts()
      .then(setAccounts)
      .catch(() => setAccounts([]));

    void listProviderCapabilities()
      .then(setCapabilities)
      .catch(() => setCapabilities([]));

    void listTransfers()
      .then(setTransfers)
      .catch(() => setTransfers([]));

    void listSyncProfiles()
      .then(setSyncProfiles)
      .catch(() => setSyncProfiles([]));

    void listConflicts(true)
      .then(setConflicts)
      .catch(() => setConflicts([]));

    void getSetting("theme")
      .then((saved) => {
        if (saved === "light" || saved === "dark" || saved === "system") {
          setTheme(saved);
        }
      })
      .catch(() => undefined);
  }, [setTheme]);

  function handleThemeChange(next: ThemePreference) {
    setTheme(next);
    if (isTauriRuntime()) {
      void setSetting("theme", next).catch(() => undefined);
    }
  }

  const currentItem = NAV_ITEMS.find((item) => item.id === activeRoute) ?? NAV_ITEMS[0]!;

  function renderRoute() {
    switch (activeRoute) {
      case "dashboard":
        return (
          <DashboardView
            summary={summary}
            activities={activities}
            onNavigate={setActiveRoute}
          />
        );
      case "accounts":
        return (
          <ConnectedAccountsView
            accounts={accounts}
            capabilities={capabilities}
            onConnectOAuth={async (provider, clientId, clientSecret) => {
              await connectOAuthAccount(provider, clientId, clientSecret);
              await refreshAccountData();
            }}
            onConnectMega={async (email, password) => {
              await connectMegaAccount(email, password);
              await refreshAccountData();
            }}
            onValidate={async (id) => {
              await validateAccount(id);
              await refreshAccountData();
            }}
            onDisconnect={async (id) => {
              await disconnectAccount(id);
              await refreshAccountData();
            }}
          />
        );
      case "explorer":
        return <CloudExplorerView accounts={accounts} />;
      case "migrate":
        return (
          <MigrationWizardView
            accounts={accounts}
            onMigrationStarted={async () => {
              await refreshAccountData();
              setActiveRoute("transfers");
            }}
          />
        );
      case "transfers":
        return (
          <ActiveTransfersView
            transfers={transfers}
            onRefresh={refreshAccountData}
            onPause={async (id) => {
              await pauseTransfer(id);
              await refreshAccountData();
            }}
            onResume={async (id) => {
              await resumeTransfer(id);
              await refreshAccountData();
            }}
            onCancel={async (id) => {
              await cancelTransfer(id);
              await refreshAccountData();
            }}
          />
        );
      case "sync":
        return (
          <SyncManagerView
            accounts={accounts}
            profiles={syncProfiles}
            onCreateProfile={async (req) => {
              await createSyncProfile(req);
              await refreshAccountData();
            }}
            onToggleEnabled={async (id, enabled) => {
              await setSyncProfileEnabled(id, enabled);
              await refreshAccountData();
            }}
            onRunNow={async (id) => {
              await runSyncProfile(id);
              await refreshAccountData();
            }}
          />
        );
      case "conflicts":
        return (
          <ConflictsView
            conflicts={conflicts}
            onResolve={async (id, policy) => {
              await resolveConflict(id, policy);
              await refreshAccountData();
            }}
          />
        );
      case "history":
        return <ActivityHistoryView activities={activities} />;
      case "security":
        return <SecurityPrivacyView />;
      case "about":
        return <AboutView appInfo={appInfo} />;
      case "settings":
        return <SettingsView theme={preference} onThemeChange={handleThemeChange} />;
      case "diagnostics":
        return <DiagnosticsView />;
      default:
        return (
          <PlannedFeatureView
            title={currentItem.label}
            milestone={currentItem.milestone}
            description="This module is part of the upcoming milestone and will be enabled once its backend integration is complete."
          />
        );
    }
  }

  return (
    <AppShell
      activeRoute={activeRoute}
      onSelectRoute={setActiveRoute}
      title={currentItem.label}
      subtitle="Move your cloud. Your way."
      topBarRight={<ThemeToggle preference={preference} onChange={handleThemeChange} />}
    >
      {renderRoute()}
    </AppShell>
  );
}
