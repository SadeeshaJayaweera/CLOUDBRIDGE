import { useCallback, useEffect, useState } from "react";
import { Check, Copy, RefreshCw, Stethoscope } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import { extractErrorMessage, getDiagnostics, type DiagnosticsSnapshot } from "@/lib/tauri";

export function DiagnosticsView() {
  const [snapshot, setSnapshot] = useState<DiagnosticsSnapshot | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const runDiagnostics = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await getDiagnostics();
      setSnapshot(data);
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to run diagnostics"));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void runDiagnostics();
  }, [runDiagnostics]);

  async function handleCopy() {
    if (!snapshot) return;
    const payload = JSON.stringify(snapshot, null, 2);
    await navigator.clipboard.writeText(payload);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }

  return (
    <div className="space-y-6">
      <Card>
        <CardHeader className="flex flex-wrap flex-row items-center justify-between gap-4">
          <div>
            <CardTitle>System & Provider Diagnostics</CardTitle>
            <CardDescription>
              Live Rclone sidecar, OAuth configuration, root listing test, and redacted logs.
            </CardDescription>
          </div>
          <div className="flex items-center gap-2">
            <Button
              variant="secondary"
              size="sm"
              disabled={!snapshot}
              onClick={() => void handleCopy()}
            >
              {copied ? (
                <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
              ) : (
                <Copy className="h-3.5 w-3.5" aria-hidden="true" />
              )}
              {copied ? "Copied (Redacted)" : "Copy Diagnostics"}
            </Button>
            <Button
              variant="default"
              size="sm"
              disabled={loading}
              onClick={() => void runDiagnostics()}
            >
              <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
              {loading ? "Running..." : "Run Live Diagnostics"}
            </Button>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          {error ? (
            <div
              role="alert"
              className="rounded-lg border border-red-500/30 bg-red-500/10 p-3 text-xs text-red-500"
            >
              {error}
            </div>
          ) : null}

          {snapshot ? (
            <div className="grid gap-3 sm:grid-cols-2 text-xs">
              <div className="rounded-lg border border-[var(--border-subtle)] p-3 space-y-1">
                <p className="font-medium text-[var(--text-primary)]">Rclone Sidecar</p>
                <p>
                  Status:{" "}
                  <Badge variant={snapshot.rclone.available ? "success" : "warning"}>
                    {snapshot.rclone.available ? "Available" : "Unavailable"}
                  </Badge>
                </p>
                <p className="text-[var(--text-muted)]">
                  Version: {snapshot.rclone.version ?? "Unknown"}
                </p>
                <p className="break-all font-mono text-[var(--text-muted)]">
                  Binary: {snapshot.rclone.binaryPath ?? "Not found"}
                </p>
                {snapshot.rclone.error ? (
                  <p className="text-red-500">{snapshot.rclone.error}</p>
                ) : null}
              </div>
              <div className="rounded-lg border border-[var(--border-subtle)] p-3 space-y-1">
                <p className="font-medium text-[var(--text-primary)]">Rclone Config Mode</p>
                <p className="text-[var(--text-muted)]">{snapshot.configMode}</p>
                <p className="text-[var(--text-muted)]">
                  Tokens are stored exclusively in the OS keychain and never written persistently to
                  disk.
                </p>
              </div>
            </div>
          ) : null}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Connected Account Health</CardTitle>
          <CardDescription>
            Per-account remote validity, keychain token presence, OAuth client ID, and live root
            listing test.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {!snapshot || snapshot.accounts.length === 0 ? (
            <EmptyState
              icon={Stethoscope}
              title={loading ? "Running account diagnostics..." : "No connected accounts"}
              description="Connect a cloud account in Cloud Accounts to inspect live diagnostics."
            />
          ) : (
            <div className="space-y-3">
              {snapshot.accounts.map((acct) => (
                <div
                  key={acct.accountId}
                  className="rounded-lg border border-[var(--border-subtle)] p-3 text-xs space-y-2"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <p className="font-medium text-sm text-[var(--text-primary)]">
                        {acct.displayName} ({acct.provider})
                      </p>
                      <p className="text-[var(--text-muted)]">{acct.accountIdentifier}</p>
                    </div>
                    <Badge variant={acct.rootListingOk ? "success" : "warning"}>
                      {acct.rootListingOk
                        ? `Root Listing OK (${acct.rootListingItemCount ?? 0} items)`
                        : "Root Listing Failed"}
                    </Badge>
                  </div>
                  <div className="flex flex-wrap gap-3 text-[var(--text-muted)]">
                    <span>Rclone remote valid: {acct.rcloneRemoteValid ? "Yes" : "No"}</span>
                    <span>Token present: {acct.tokenPresent ? "Yes" : "No"}</span>
                    <span>
                      OAuth Client ID configured: {acct.oauthClientIdConfigured ? "Yes" : "No"}
                    </span>
                  </div>
                  {acct.rootListingError ? (
                    <p className="rounded bg-red-500/10 p-2 text-red-500 break-words">
                      {acct.rootListingError}
                    </p>
                  ) : null}
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Recent Logs (Last 50, Redacted)</CardTitle>
        </CardHeader>
        <CardContent>
          {!snapshot || snapshot.recentLogs.length === 0 ? (
            <p className="text-xs text-[var(--text-muted)]">No activity logs recorded yet.</p>
          ) : (
            <ul className="max-h-72 overflow-y-auto divide-y divide-[var(--border-subtle)] text-xs font-mono">
              {snapshot.recentLogs.map((log) => (
                <li key={log.id} className="py-1.5 flex items-start justify-between gap-3">
                  <span className="break-words">
                    [{log.severity.toUpperCase()}] [{log.category}/{log.action}] {log.message}
                  </span>
                  <span className="shrink-0 text-[var(--text-muted)]">{log.createdAt}</span>
                </li>
              ))}
            </ul>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
