import { AlertTriangle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import type { ConflictRecord } from "@/lib/tauri";

interface ConflictsViewProps {
  conflicts: ConflictRecord[];
  onResolve: (
    conflictId: string,
    policy: "keep_source" | "keep_destination" | "keep_both" | "dismissed"
  ) => Promise<void>;
}

export function ConflictsView({ conflicts, onResolve }: ConflictsViewProps) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Conflict Resolution</CardTitle>
        <CardDescription>
          When CloudBridge cannot safely determine which version is newer, it preserves both or
          asks you here.
        </CardDescription>
      </CardHeader>
      <CardContent>
        {conflicts.length === 0 ? (
          <EmptyState
            icon={AlertTriangle}
            title="No pending conflicts"
            description="Synchronization conflicts requiring manual review will appear here."
          />
        ) : (
          <ul className="divide-y divide-[var(--border-subtle)]">
            {conflicts.map((c) => (
              <li key={c.id} className="space-y-2 py-3">
                <div className="flex items-center justify-between gap-2">
                  <p className="text-sm font-medium text-[var(--text-primary)]">{c.relativePath}</p>
                  <Badge variant="warning">{c.resolutionStatus}</Badge>
                </div>
                <p className="text-xs text-[var(--text-muted)]">{c.reason}</p>
                <div className="flex flex-wrap gap-2">
                  <Button
                    size="sm"
                    variant="default"
                    onClick={() => void onResolve(c.id, "keep_both")}
                  >
                    Keep Both (Safe Default)
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => void onResolve(c.id, "keep_source")}
                  >
                    Keep Source
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => void onResolve(c.id, "keep_destination")}
                  >
                    Keep Destination
                  </Button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}
