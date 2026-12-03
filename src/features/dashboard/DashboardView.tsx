import {
  Activity,
  AlertCircle,
  ArrowLeftRight,
  CheckCircle2,
  Cloud,
  HardDrive,
  RefreshCw,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import type { ActivityLogEntry, DashboardSummary } from "@/lib/tauri";
import { formatBytes } from "@/lib/utils";
import type { AppRoute } from "@/types/navigation";

interface DashboardViewProps {
  summary: DashboardSummary;
  activities: ActivityLogEntry[];
  onNavigate: (route: AppRoute) => void;
}

export function DashboardView({ summary, activities, onNavigate }: DashboardViewProps) {
  const stats = [
    {
      label: "Connected Accounts",
      value: String(summary.connectedAccounts),
      icon: Cloud,
      tone: "text-[var(--accent-primary)]",
    },
    {
      label: "Active Transfers",
      value: String(summary.activeTransfers),
      icon: ArrowLeftRight,
      tone: "text-[var(--accent-primary)]",
    },
    {
      label: "Completed Migrations",
      value: String(summary.completedMigrations),
      icon: CheckCircle2,
      tone: "text-emerald-500",
    },
    {
      label: "Failed Transfers",
      value: String(summary.failedTransfers),
      icon: AlertCircle,
      tone: summary.failedTransfers > 0 ? "text-red-500" : "text-[var(--text-muted)]",
    },
    {
      label: "Total Bytes Transferred",
      value: formatBytes(summary.totalBytesTransferred),
      icon: HardDrive,
      tone: "text-[var(--text-secondary)]",
    },
    {
      label: "Active Sync Profiles",
      value: String(summary.activeSyncProfiles),
      icon: RefreshCw,
      tone: "text-[var(--accent-primary)]",
    },
  ];

  return (
    <div className="space-y-6">
      <section aria-label="Overview metrics" className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {stats.map((stat) => {
          const Icon = stat.icon;
          return (
            <Card key={stat.label}>
              <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-2">
                <CardTitle className="text-xs font-medium text-[var(--text-muted)]">
                  {stat.label}
                </CardTitle>
                <Icon className={`h-4 w-4 ${stat.tone}`} aria-hidden="true" />
              </CardHeader>
              <CardContent>
                <p className="text-2xl font-semibold tracking-tight text-[var(--text-primary)]">
                  {stat.value}
                </p>
              </CardContent>
            </Card>
          );
        })}
      </section>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader className="flex flex-row items-center justify-between">
            <div>
              <CardTitle>Connected Cloud Accounts</CardTitle>
              <CardDescription>OneDrive, Google Drive, and MEGA</CardDescription>
            </div>
            <Button variant="secondary" size="sm" onClick={() => onNavigate("accounts")}>
              Manage
            </Button>
          </CardHeader>
          <CardContent>
            <EmptyState
              icon={Cloud}
              title="No cloud accounts connected"
              description="Provider authentication (OneDrive, Google Drive, and MEGA) will be enabled in Milestone 2 with OS Keychain / Credential Manager storage."
              action={
                <Button variant="outline" size="sm" disabled title="Available in Milestone 2">
                  Connect Account (Milestone 2)
                </Button>
              }
            />
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex flex-row items-center justify-between">
            <div>
              <CardTitle>Active Synchronization Profiles</CardTitle>
              <CardDescription>Scheduled and incremental sync rules</CardDescription>
            </div>
            <Button variant="secondary" size="sm" onClick={() => onNavigate("sync")}>
              View Sync
            </Button>
          </CardHeader>
          <CardContent>
            <EmptyState
              icon={RefreshCw}
              title="No active sync profiles"
              description="One-way, incremental, and protected bidirectional synchronization will be enabled in Milestone 4."
              action={
                <Button variant="outline" size="sm" disabled title="Available in Milestone 4">
                  Create Sync Profile (Milestone 4)
                </Button>
              }
            />
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <div>
            <CardTitle>Recent Activity</CardTitle>
            <CardDescription>Local audit trail from SQLite</CardDescription>
          </div>
          <Button variant="ghost" size="sm" onClick={() => onNavigate("history")}>
            Full History
          </Button>
        </CardHeader>
        <CardContent>
          {activities.length === 0 ? (
            <EmptyState
              icon={Activity}
              title="No recorded activity yet"
              description="Database initialization, account events, migrations, and sync runs appear here."
            />
          ) : (
            <ul className="divide-y divide-[var(--border-subtle)]">
              {activities.map((entry) => (
                <li key={entry.id} className="flex items-center justify-between gap-4 py-3 text-sm">
                  <div className="min-w-0">
                    <p className="truncate font-medium text-[var(--text-primary)]">
                      {entry.message}
                    </p>
                    <p className="text-xs text-[var(--text-muted)]">
                      {entry.category} · {entry.action}
                    </p>
                  </div>
                  <Badge
                    variant={
                      entry.severity === "error"
                        ? "danger"
                        : entry.severity === "warning"
                          ? "warning"
                          : "neutral"
                    }
                  >
                    {entry.severity}
                  </Badge>
                </li>
              ))}
            </ul>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
