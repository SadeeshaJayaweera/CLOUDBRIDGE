import {
  Activity,
  AlertTriangle,
  ArrowLeftRight,
  Cloud,
  FolderOpen,
  History,
  Info,
  LayoutDashboard,
  RefreshCw,
  Send,
  Settings,
  ShieldCheck,
  Stethoscope,
  type LucideIcon,
} from "lucide-react";
import { cn } from "@/lib/utils";
import { NAV_ITEMS, type AppRoute } from "@/types/navigation";

const ROUTE_ICONS: Record<AppRoute, LucideIcon> = {
  dashboard: LayoutDashboard,
  accounts: Cloud,
  explorer: FolderOpen,
  migrate: Send,
  transfers: ArrowLeftRight,
  sync: RefreshCw,
  conflicts: AlertTriangle,
  history: History,
  settings: Settings,
  diagnostics: Stethoscope,
  security: ShieldCheck,
  about: Info,
};

interface SidebarProps {
  activeRoute: AppRoute;
  onSelectRoute: (route: AppRoute) => void;
}

const GROUPS: Array<{ id: "core" | "operations" | "system"; title: string }> = [
  { id: "core", title: "Workspace" },
  { id: "operations", title: "Migrations & Sync" },
  { id: "system", title: "System" },
];

export function Sidebar({ activeRoute, onSelectRoute }: SidebarProps) {
  return (
    <aside className="flex h-full w-64 shrink-0 flex-col border-r border-[var(--border-subtle)] bg-[var(--bg-surface)]">
      <div className="flex items-center gap-2.5 border-b border-[var(--border-subtle)] px-5 py-4">
        <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-[var(--accent-primary)] text-white shadow-sm">
          <Activity className="h-5 w-5" aria-hidden="true" />
        </div>
        <div className="min-w-0">
          <p className="truncate text-sm font-semibold tracking-tight text-[var(--text-primary)]">
            CloudBridge
          </p>
          <p className="truncate text-[11px] text-[var(--text-muted)]">
            Move your cloud. Your way.
          </p>
        </div>
      </div>

      <nav aria-label="Primary" className="flex-1 space-y-5 overflow-y-auto px-3 py-4">
        {GROUPS.map((group) => {
          const items = NAV_ITEMS.filter((item) => item.group === group.id);
          return (
            <div key={group.id}>
              <p className="mb-1.5 px-2.5 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                {group.title}
              </p>
              <ul className="space-y-0.5">
                {items.map((item) => {
                  const Icon = ROUTE_ICONS[item.id];
                  const isActive = activeRoute === item.id;
                  return (
                    <li key={item.id}>
                      <button
                        type="button"
                        onClick={() => onSelectRoute(item.id)}
                        aria-current={isActive ? "page" : undefined}
                        className={cn(
                          "flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-sm font-medium transition-colors cursor-pointer",
                          isActive
                            ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                            : "text-[var(--text-secondary)] hover:bg-[var(--bg-surface-muted)] hover:text-[var(--text-primary)]"
                        )}
                      >
                        <span className="flex items-center gap-2.5 truncate">
                          <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
                          <span className="truncate">{item.label}</span>
                        </span>
                        {item.milestone > 1 ? (
                          <span className="rounded px-1.5 py-0.5 text-[10px] font-medium text-[var(--text-muted)] bg-[var(--bg-surface-muted)]">
                            M{item.milestone}
                          </span>
                        ) : null}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>
          );
        })}
      </nav>

      <div className="border-t border-[var(--border-subtle)] px-4 py-3">
        <div className="flex items-center gap-2 text-xs text-[var(--text-muted)]">
          <ShieldCheck className="h-4 w-4 text-emerald-500 shrink-0" aria-hidden="true" />
          <span className="truncate">Local-only execution</span>
        </div>
      </div>
    </aside>
  );
}
