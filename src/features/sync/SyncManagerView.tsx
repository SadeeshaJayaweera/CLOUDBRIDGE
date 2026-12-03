import { useState } from "react";
import { Pause, Play, RefreshCw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import type { AccountRecord, SyncMode, SyncProfileRecord } from "@/lib/tauri";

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
      });
      setName("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to create sync profile");
    } finally {
      setBusy(false);
    }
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
                    </div>
                    <p className="text-xs text-[var(--text-muted)]">
                      {p.sourcePath} → {p.destinationPath}
                    </p>
                  </div>
                  <div className="flex gap-2">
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
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm sm:col-span-2"
            >
              <option value="one_way">One-Way Sync (Recommended)</option>
              <option value="incremental">Incremental Sync</option>
              <option value="bidirectional">Bidirectional Sync (Capability-Guarded)</option>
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
