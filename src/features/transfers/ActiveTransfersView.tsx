import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ArrowLeftRight, FileText, Pause, Play, RefreshCw, ShieldCheck, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import {
  exportMigrationReport,
  isTauriRuntime,
  verifyTransferIntegrity,
  type TransferRecord,
  type VerificationReport,
} from "@/lib/tauri";
import { formatBytes } from "@/lib/utils";

interface LiveProgressEvent {
  transferId: string;
  status: string;
  bytesTransferred: number;
  totalBytes: number;
  completedFiles: number;
  speedBytesPerSec: number;
  etaSeconds: number | null;
  percentage: number | null;
  currentFile: string | null;
}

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
  const [liveMap, setLiveMap] = useState<Record<string, LiveProgressEvent>>({});
  const [verification, setVerification] = useState<VerificationReport | null>(null);
  const [reportMarkdown, setReportMarkdown] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    void listen<LiveProgressEvent>("transfer-progress", (event) => {
      setLiveMap((prev) => ({
        ...prev,
        [event.payload.transferId]: event.payload,
      }));
      if (event.payload.status === "completed") {
        void onRefresh();
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [onRefresh]);

  async function handleVerify(id: string) {
    const res = await verifyTransferIntegrity(id);
    setVerification(res);
  }

  async function handleExport(id: string) {
    const rep = await exportMigrationReport(id);
    setReportMarkdown(rep.markdown);
  }

  return (
    <Card>
      <CardHeader className="flex flex-row items-center justify-between">
        <div>
          <CardTitle>Transfers & Queue</CardTitle>
          <CardDescription>Durable cloud-to-cloud transfer jobs with live progress</CardDescription>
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
              const live = liveMap[job.id];
              const transferred = live ? live.bytesTransferred : job.transferredBytes;
              const total = live && live.totalBytes > 0 ? live.totalBytes : job.totalBytes;
              const completedFiles = live ? live.completedFiles : job.completedFiles;
              const pct =
                live && live.percentage !== null
                  ? Math.round(live.percentage)
                  : total > 0
                    ? Math.min(100, Math.round((transferred / total) * 100))
                    : null;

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
                        {completedFiles}/{job.totalFiles} files · {formatBytes(transferred)}
                        {total > 0 ? ` / ${formatBytes(total)}` : ""}
                        {pct !== null ? ` (${pct}%)` : " (size unknown)"}
                        {live && live.speedBytesPerSec > 0
                          ? ` · ${formatBytes(live.speedBytesPerSec)}/s`
                          : ""}
                        {live && live.etaSeconds !== null ? ` · ETA ${live.etaSeconds}s` : ""}
                      </p>
                      {live?.currentFile ? (
                        <p className="truncate text-[11px] text-[var(--text-muted)]">
                          Current: {live.currentFile}
                        </p>
                      ) : null}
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

                  {pct !== null ? (
                    <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface-muted)]">
                      <div
                        className="h-full bg-[var(--accent-primary)] transition-all"
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                  ) : null}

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
                    {job.status === "completed" || job.status === "partial" ? (
                      <>
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={() => void handleVerify(job.id)}
                        >
                          <ShieldCheck className="h-3.5 w-3.5" />
                          Verify
                        </Button>
                        <Button
                          variant="outline"
                          size="sm"
                          onClick={() => void handleExport(job.id)}
                        >
                          <FileText className="h-3.5 w-3.5" />
                          Export Report
                        </Button>
                      </>
                    ) : null}
                  </div>
                </li>
              );
            })}
          </ul>
        )}
        {verification ? (
          <div className="mt-4 rounded-lg border border-[var(--border-subtle)] p-3 text-xs">
            <p className="font-semibold text-[var(--text-primary)]">
              Verification ({verification.mode}): {verification.passed ? "PASSED" : "FAILED"}
            </p>
            <p className="text-[var(--text-muted)]">{verification.summary}</p>
          </div>
        ) : null}
        {reportMarkdown ? (
          <pre className="mt-4 max-h-56 overflow-auto rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-3 text-xs">
            {reportMarkdown}
          </pre>
        ) : null}
      </CardContent>
    </Card>
  );
}
