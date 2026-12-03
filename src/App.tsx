import { useEffect, useState } from "react";
import { AppShell } from "@/components/layout/AppShell";
import { ThemeToggle } from "@/components/layout/ThemeToggle";
import { ConnectedAccountsView } from "@/features/accounts/ConnectedAccountsView";
import { DashboardView } from "@/features/dashboard/DashboardView";
import { CloudExplorerView } from "@/features/explorer/CloudExplorerView";
import { ActivityHistoryView } from "@/features/history/ActivityHistoryView";
import { MigrationWizardView } from "@/features/migration/MigrationWizardView";
import { SettingsView } from "@/features/settings/SettingsView";
import { AboutView } from "@/features/system/AboutView";
import { PlannedFeatureView } from "@/features/system/PlannedFeatureView";
import { SecurityPrivacyView } from "@/features/system/SecurityPrivacyView";
import { useTheme, type ThemePreference } from "@/hooks/useTheme";
import {
  connectMegaAccount,
  disconnectAccount,
  getAppInfo,
  getDashboardSummary,
  getSetting,
  isTauriRuntime,
  listAccounts,
  listActivityLogs,
  listProviderCapabilities,
  setSetting,
  validateAccount,
  type AccountRecord,
  type ActivityLogEntry,
  type AppInfo,
  type DashboardSummary,
  type ProviderCapabilities,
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
  const { preference, setTheme } = useTheme();

  async function refreshAccountData() {
    if (!isTauriRuntime()) return;
    const [nextSummary, nextActivities, nextAccounts] = await Promise.all([
      getDashboardSummary(),
      listActivityLogs(25),
      listAccounts(),
    ]);
    setSummary(nextSummary);
    setActivities(nextActivities);
    setAccounts(nextAccounts);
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
        return <MigrationWizardView accounts={accounts} />;
      case "history":
        return <ActivityHistoryView activities={activities} />;
      case "security":
        return <SecurityPrivacyView />;
      case "about":
        return <AboutView appInfo={appInfo} />;
      case "settings":
        return <SettingsView theme={preference} onThemeChange={handleThemeChange} />;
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
