import { ArrowLeftRight, Pause, Play, RefreshCw, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import type { TransferRecord } from "@/lib/tauri";
import { formatBytes } from "@/lib/utils";

interface ActiveTransfersViewProps {
  transfers: TransferRecord[];
  onRefresh: () => Promise<void>;
  onPause: (id: string) => Promise<void>;
  onResume: (id: string) => Promise<void>;
  onCancel: (id: string) => Promise<void>;
}

export function ActiveTransfersView({
  transfers,
  onRefresh,
  onPause,
  onResume,
  onCancel,
}: ActiveTransfersViewProps) {
  return (
    <Card>
      <CardHeader className="flex flex-row items-center justify-between">
        <div>
          <CardTitle>Transfers & Queue</CardTitle>
          <CardDescription>Persistent cloud-to-cloud transfer jobs</CardDescription>
        </div>
        <Button variant="secondary" size="sm" onClick={() => void onRefresh()}>
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </CardHeader>
      <CardContent>
        {transfers.length === 0 ? (
          <EmptyState
            icon={ArrowLeftRight}
            title="No transfer jobs yet"
            description="Start a migration from the New Migration wizard to track live progress, pause, resume, or cancel jobs."
          />
        ) : (
          <ul className="space-y-4">
            {transfers.map((job) => {
              const pct =
                job.totalBytes > 0
                  ? Math.min(100, Math.round((job.transferredBytes / job.totalBytes) * 100))
                  : 0;
              return (
                <li
                  key={job.id}
                  className="rounded-xl border border-[var(--border-subtle)] p-4 space-y-3"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="min-w-0">
                      <p className="truncate text-sm font-medium text-[var(--text-primary)]">
                        {job.sourcePath} → {job.destinationPath}
                      </p>
                      <p className="text-xs text-[var(--text-muted)]">
                        {job.completedFiles}/{job.totalFiles} files ·{" "}
                        {formatBytes(job.transferredBytes)} / {formatBytes(job.totalBytes)} ({pct}%)
                      </p>
                    </div>
                    <Badge
                      variant={
                        job.status === "completed"
                          ? "success"
                          : job.status === "failed" || job.status === "partial"
                            ? "danger"
                            : job.status === "running"
                              ? "accent"
                              : "neutral"
                      }
                    >
                      {job.status}
                    </Badge>
                  </div>

                  <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface-muted)]">
                    <div
                      className="h-full bg-[var(--accent-primary)] transition-all"
                      style={{ width: `${pct}%` }}
                    />
                  </div>

                  {job.errorMessage ? (
                    <p className="text-xs text-red-500">{job.errorMessage}</p>
                  ) : null}

                  <div className="flex flex-wrap gap-2">
                    {job.status === "running" || job.status === "queued" ? (
                      <Button variant="secondary" size="sm" onClick={() => void onPause(job.id)}>
                        <Pause className="h-3.5 w-3.5" />
                        Pause
                      </Button>
                    ) : null}
                    {job.status === "paused" || job.status === "failed" || job.status === "partial" ? (
                      <Button variant="secondary" size="sm" onClick={() => void onResume(job.id)}>
                        <Play className="h-3.5 w-3.5" />
                        Resume / Retry
                      </Button>
                    ) : null}
                    {job.status === "running" || job.status === "queued" || job.status === "paused" ? (
                      <Button variant="outline" size="sm" onClick={() => void onCancel(job.id)}>
                        <XCircle className="h-3.5 w-3.5" />
                        Cancel
                      </Button>
                    ) : null}
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}
