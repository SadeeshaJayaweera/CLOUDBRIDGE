import { History } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import type { ActivityLogEntry } from "@/lib/tauri";

interface ActivityHistoryViewProps {
  activities: ActivityLogEntry[];
}

export function ActivityHistoryView({ activities }: ActivityHistoryViewProps) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Activity History</CardTitle>
        <CardDescription>Persistent local log of CloudBridge events</CardDescription>
      </CardHeader>
      <CardContent>
        {activities.length === 0 ? (
          <EmptyState
            icon={History}
            title="No activity recorded"
            description="System, account, migration, and synchronization events will appear here."
          />
        ) : (
          <ul className="divide-y divide-[var(--border-subtle)]">
            {activities.map((entry) => (
              <li key={entry.id} className="flex items-center justify-between gap-4 py-3 text-sm">
                <div className="min-w-0">
                  <p className="truncate font-medium text-[var(--text-primary)]">{entry.message}</p>
                  <p className="text-xs text-[var(--text-muted)]">
                    {entry.category} · {entry.action} · {entry.createdAt}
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
  );
}
