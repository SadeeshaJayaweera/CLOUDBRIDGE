import { useState } from "react";
import { Eye, History, Pause, Play, RefreshCw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import {
  extractErrorMessage,
  listSyncRuns,
  previewSyncProfile,
  type AccountRecord,
  type SyncDryRunPreview,
  type SyncMode,
  type SyncProfileRecord,
  type SyncRunRecord,
} from "@/lib/tauri";

interface SyncManagerViewProps {
  accounts: AccountRecord[];
  profiles: SyncProfileRecord[];
  onCreateProfile: (request: {
    name: string;
    sourceAccountId: string;
    destinationAccountId: string;
    sourcePath: string;
    destinationPath: string;
    mode: SyncMode;
    scheduleCron?: string | null;
  }) => Promise<void>;
  onToggleEnabled: (id: string, enabled: boolean) => Promise<void>;
  onRunNow: (id: string) => Promise<void>;
}

export function SyncManagerView({
  accounts,
  profiles,
  onCreateProfile,
  onToggleEnabled,
  onRunNow,
}: SyncManagerViewProps) {
  const [name, setName] = useState("");
  const [sourceAccountId, setSourceAccountId] = useState(accounts[0]?.id ?? "");
  const [destinationAccountId, setDestinationAccountId] = useState(accounts[1]?.id ?? "");
  const [sourcePath, setSourcePath] = useState("/");
  const [destinationPath, setDestinationPath] = useState("/");
  const [mode, setMode] = useState<SyncMode>("one_way");
  const [scheduleCron, setScheduleCron] = useState("");
  const [preview, setPreview] = useState<SyncDryRunPreview | null>(null);
  const [runs, setRuns] = useState<SyncRunRecord[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function handleSubmit(event: React.FormEvent) {
    event.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await onCreateProfile({
        name,
        sourceAccountId,
        destinationAccountId,
        sourcePath,
        destinationPath,
        mode,
        scheduleCron: scheduleCron || null,
      });
      setName("");
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to create sync profile"));
    } finally {
      setBusy(false);
    }
  }

  async function handlePreview(id: string) {
    setError(null);
    try {
      const res = await previewSyncProfile(id);
      setPreview(res);
    } catch (err) {
      setError(extractErrorMessage(err, "Dry-run preview failed"));
    }
  }

  async function handleHistory(id: string) {
    const res = await listSyncRuns(id);
    setRuns(res);
  }

  return (
    <div className="space-y-6">
      <Card>
        <CardHeader>
          <CardTitle>Synchronization Profiles</CardTitle>
          <CardDescription>
            One-way, incremental, and capability-guarded bidirectional sync. Deletions are never
            silently propagated.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {profiles.length === 0 ? (
            <EmptyState
              icon={RefreshCw}
              title="No synchronization profiles"
              description="Create a one-way or incremental sync profile below once at least one cloud account is connected."
            />
          ) : (
            <ul className="divide-y divide-[var(--border-subtle)]">
              {profiles.map((p) => (
                <li key={p.id} className="flex flex-wrap items-center justify-between gap-4 py-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <p className="text-sm font-medium text-[var(--text-primary)]">{p.name}</p>
                      <Badge variant="accent">{p.mode}</Badge>
                      <Badge variant={p.enabled ? "success" : "neutral"}>
                        {p.enabled ? "Enabled" : "Paused"}
                      </Badge>
                      {p.scheduleCron ? <Badge variant="neutral">{p.scheduleCron}</Badge> : null}
                    </div>
                    <p className="text-xs text-[var(--text-muted)]">
                      {p.sourcePath} → {p.destinationPath}
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => void handlePreview(p.id)}
                    >
                      <Eye className="h-3.5 w-3.5" />
                      Dry Run
                    </Button>
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => void handleHistory(p.id)}
                    >
                      <History className="h-3.5 w-3.5" />
                      Runs
                    </Button>
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => void onToggleEnabled(p.id, !p.enabled)}
                    >
                      {p.enabled ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
                      {p.enabled ? "Pause" : "Enable"}
                    </Button>
                    <Button size="sm" onClick={() => void onRunNow(p.id)}>
                      <RefreshCw className="h-3.5 w-3.5" />
                      Run Sync
                    </Button>
                  </div>
                </li>
              ))}
            </ul>
          )}

          {preview ? (
            <div className="mt-4 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-3 text-xs space-y-1">
              <p className="font-semibold text-[var(--text-primary)]">
                Dry-Run Preview: {preview.newCount} new · {preview.modifiedCount} modified ·{" "}
                {preview.deletedCount} deleted (protected) · {preview.conflictCount} conflicts
              </p>
              <p className="text-[var(--text-muted)]">{preview.deletionProtectionNotice}</p>
            </div>
          ) : null}

          {runs.length > 0 ? (
            <div className="mt-4 rounded-lg border border-[var(--border-subtle)] p-3 text-xs space-y-1">
              <p className="font-semibold text-[var(--text-primary)]">Recent Sync Runs</p>
              {runs.map((r) => (
                <p key={r.id} className="text-[var(--text-muted)]">
                  {r.startedAt} · {r.status} · +{r.filesAdded} added · {r.filesUpdated} updated ·{" "}
                  {r.conflictsDetected} conflicts
                </p>
              ))}
            </div>
          ) : null}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Create Sync Profile</CardTitle>
        </CardHeader>
        <CardContent>
          <form onSubmit={(e) => void handleSubmit(e)} className="grid gap-3 sm:grid-cols-2">
            <input
              type="text"
              required
              placeholder="Profile name"
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm sm:col-span-2"
            />
            <select
              aria-label="Source account"
              value={sourceAccountId}
              onChange={(e) => setSourceAccountId(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
            >
              <option value="">Source account...</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.displayName} ({a.provider})
                </option>
              ))}
            </select>
            <select
              aria-label="Destination account"
              value={destinationAccountId}
              onChange={(e) => setDestinationAccountId(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
            >
              <option value="">Destination account...</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.displayName} ({a.provider})
                </option>
              ))}
            </select>
            <input
              type="text"
              value={sourcePath}
              onChange={(e) => setSourcePath(e.target.value)}
              placeholder="/Source"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
            />
            <input
              type="text"
              value={destinationPath}
              onChange={(e) => setDestinationPath(e.target.value)}
              placeholder="/Destination"
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
            />
            <select
              aria-label="Sync mode"
              value={mode}
              onChange={(e) => setMode(e.target.value as SyncMode)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
            >
              <option value="one_way">One-Way Sync (Recommended)</option>
              <option value="incremental">Incremental Sync</option>
              <option value="bidirectional">Bidirectional Sync (Capability-Guarded)</option>
            </select>
            <select
              aria-label="Sync schedule"
              value={scheduleCron}
              onChange={(e) => setScheduleCron(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
            >
              <option value="">Manual only</option>
              <option value="every:15m">Every 15 minutes</option>
              <option value="every:1h">Every hour</option>
              <option value="every:6h">Every 6 hours</option>
              <option value="every:24h">Daily (24 hours)</option>
            </select>
            {error ? <p className="text-xs text-red-500 sm:col-span-2">{error}</p> : null}
            <div className="sm:col-span-2">
              <Button type="submit" disabled={busy || !sourceAccountId || !destinationAccountId}>
                {busy ? "Creating..." : "Create Profile"}
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>
    </div>
  );
}
