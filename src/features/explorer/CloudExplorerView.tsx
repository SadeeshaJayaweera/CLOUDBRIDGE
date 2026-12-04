import { useCallback, useEffect, useState } from "react";
import { ArrowUp, ChevronRight, File, Folder, FolderOpen, FolderPlus, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import {
  browseCloudFolder,
  createCloudFolder,
  extractErrorMessage,
  type AccountRecord,
  type CloudItem,
} from "@/lib/tauri";
import { formatBytes } from "@/lib/utils";

interface CloudExplorerViewProps {
  accounts: AccountRecord[];
}

export function CloudExplorerView({ accounts }: CloudExplorerViewProps) {
  const [selectedAccountId, setSelectedAccountId] = useState<string>(accounts[0]?.id ?? "");
  const [currentPath, setCurrentPath] = useState("/");
  const [items, setItems] = useState<CloudItem[]>([]);
  const [newFolderName, setNewFolderName] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadFolder = useCallback(async (accountId: string, path: string) => {
    if (!accountId) return;
    setLoading(true);
    setError(null);
    try {
      const page = await browseCloudFolder(accountId, path);
      setItems(page.items);
      setCurrentPath(path);
    } catch (err) {
      // WHY: Clear stale items and surface the real backend error instead of showing "empty folder".
      setItems([]);
      setError(extractErrorMessage(err, "Failed to list cloud folder"));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (accounts.length === 0) {
      setSelectedAccountId("");
      setItems([]);
      return;
    }
    if (!accounts.some((account) => account.id === selectedAccountId)) {
      setSelectedAccountId(accounts[0]?.id ?? "");
    }
  }, [accounts, selectedAccountId]);

  useEffect(() => {
    if (!selectedAccountId) return;
    void loadFolder(selectedAccountId, "/");
  }, [selectedAccountId, loadFolder]);

  async function handleCreateFolder(event: React.FormEvent) {
    event.preventDefault();
    const trimmed = newFolderName.trim();
    if (!trimmed || !selectedAccountId) return;
    const target =
      currentPath === "/" ? `/${trimmed}` : `${currentPath.replace(/\/$/, "")}/${trimmed}`;
    setError(null);
    try {
      await createCloudFolder(selectedAccountId, target);
      setNewFolderName("");
      await loadFolder(selectedAccountId, currentPath);
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to create folder"));
    }
  }

  function goUp() {
    if (currentPath === "/") return;
    const parts = currentPath.split("/").filter(Boolean);
    parts.pop();
    const parent = parts.length === 0 ? "/" : `/${parts.join("/")}`;
    void loadFolder(selectedAccountId, parent);
  }

  if (accounts.length === 0) {
    return (
      <Card>
        <CardContent className="pt-6">
          <EmptyState
            icon={FolderOpen}
            title="No connected cloud accounts"
            description="Connect a cloud account in Cloud Accounts before browsing remote files and folders."
          />
        </CardContent>
      </Card>
    );
  }

  const segments = currentPath.split("/").filter(Boolean);

  return (
    <Card>
      <CardHeader className="flex flex-wrap flex-row items-center justify-between gap-4">
        <div className="space-y-1">
          <CardTitle>Cloud Explorer</CardTitle>
          <CardDescription className="flex flex-wrap items-center gap-1">
            <button
              type="button"
              onClick={() => void loadFolder(selectedAccountId, "/")}
              className="hover:underline cursor-pointer font-medium"
            >
              Root
            </button>
            {segments.map((seg, idx) => {
              const segPath = `/${segments.slice(0, idx + 1).join("/")}`;
              return (
                <span key={segPath} className="inline-flex items-center gap-1">
                  <ChevronRight className="h-3 w-3" />
                  <button
                    type="button"
                    onClick={() => void loadFolder(selectedAccountId, segPath)}
                    className="hover:underline cursor-pointer"
                  >
                    {seg}
                  </button>
                </span>
              );
            })}
          </CardDescription>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <select
            aria-label="Select cloud account"
            value={selectedAccountId}
            onChange={(e) => {
              setSelectedAccountId(e.target.value);
            }}
            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-1.5 text-sm"
          >
            {accounts.map((a) => (
              <option key={a.id} value={a.id}>
                {a.displayName} ({a.provider})
              </option>
            ))}
          </select>
          <Button
            variant="outline"
            size="sm"
            disabled={loading || currentPath === "/"}
            onClick={goUp}
          >
            <ArrowUp className="h-3.5 w-3.5" aria-hidden="true" />
            Up
          </Button>
          <Button
            variant="secondary"
            size="sm"
            disabled={loading || !selectedAccountId}
            onClick={() => void loadFolder(selectedAccountId, currentPath)}
          >
            <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
            {loading ? "Loading..." : "Refresh"}
          </Button>
        </div>
      </CardHeader>
      <CardContent className="space-y-4">
        <form onSubmit={(e) => void handleCreateFolder(e)} className="flex gap-2">
          <input
            type="text"
            value={newFolderName}
            onChange={(e) => setNewFolderName(e.target.value)}
            placeholder="New folder name..."
            className="flex-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-1.5 text-sm"
          />
          <Button type="submit" variant="secondary" size="sm" disabled={!newFolderName.trim()}>
            <FolderPlus className="h-3.5 w-3.5" aria-hidden="true" />
            Create Folder
          </Button>
        </form>

        {error ? (
          <div
            role="alert"
            className="rounded-lg border border-red-500/30 bg-red-500/10 p-3 text-xs text-red-500"
          >
            {error}
          </div>
        ) : null}

        {loading && items.length === 0 ? (
          <EmptyState
            icon={RefreshCw}
            title="Loading remote folder..."
            description="Fetching files and folders from the selected cloud provider."
          />
        ) : error ? null : items.length === 0 ? (
          <EmptyState
            icon={FolderOpen}
            title="This folder is empty"
            description="No files or subfolders were found in this directory."
          />
        ) : (
          <ul className="divide-y divide-[var(--border-subtle)]">
            {items.map((item) => (
              <li
                key={item.id}
                className="flex items-center justify-between gap-4 py-2.5 text-sm"
              >
                <button
                  type="button"
                  disabled={!item.isDir}
                  onClick={() => item.isDir && void loadFolder(selectedAccountId, item.path)}
                  className="flex min-w-0 items-center gap-2.5 text-left disabled:cursor-default cursor-pointer"
                >
                  {item.isDir ? (
                    <Folder className="h-4 w-4 text-[var(--accent-primary)] shrink-0" />
                  ) : (
                    <File className="h-4 w-4 text-[var(--text-muted)] shrink-0" />
                  )}
                  <span className="truncate font-medium text-[var(--text-primary)]">
                    {item.name}
                  </span>
                  {item.isDir ? <ChevronRight className="h-3.5 w-3.5 text-[var(--text-muted)]" /> : null}
                </button>
                <span className="text-xs text-[var(--text-muted)]">
                  {item.isDir ? "Folder" : formatBytes(item.size)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}
