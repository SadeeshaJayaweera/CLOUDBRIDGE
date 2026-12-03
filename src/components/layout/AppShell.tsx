import { Sidebar } from "@/components/layout/Sidebar";
import { TopBar } from "@/components/layout/TopBar";
import type { AppRoute } from "@/types/navigation";

interface AppShellProps {
  activeRoute: AppRoute;
  onSelectRoute: (route: AppRoute) => void;
  title: string;
  subtitle?: string;
  topBarRight?: React.ReactNode;
  children: React.ReactNode;
}

export function AppShell({
  activeRoute,
  onSelectRoute,
  title,
  subtitle,
  topBarRight,
  children,
}: AppShellProps) {
  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[var(--bg-app)] text-[var(--text-primary)]">
      <Sidebar activeRoute={activeRoute} onSelectRoute={onSelectRoute} />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar title={title} subtitle={subtitle} rightSlot={topBarRight} />
        <main className="flex-1 overflow-y-auto p-6">{children}</main>
      </div>
    </div>
  );
}
