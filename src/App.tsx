import { useEffect, useState } from "react";
import { AppShell } from "@/components/layout/AppShell";
import { ThemeToggle } from "@/components/layout/ThemeToggle";
import { DashboardView } from "@/features/dashboard/DashboardView";
import { ActivityHistoryView } from "@/features/history/ActivityHistoryView";
import { SettingsView } from "@/features/settings/SettingsView";
import { AboutView } from "@/features/system/AboutView";
import { PlannedFeatureView } from "@/features/system/PlannedFeatureView";
import { SecurityPrivacyView } from "@/features/system/SecurityPrivacyView";
import { useTheme, type ThemePreference } from "@/hooks/useTheme";
import {
  getAppInfo,
  getDashboardSummary,
  getSetting,
  isTauriRuntime,
  listActivityLogs,
  setSetting,
  type ActivityLogEntry,
  type AppInfo,
  type DashboardSummary,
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
  const { preference, setTheme } = useTheme();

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
