import { useCallback, useEffect, useState } from "react";
import { ArrowRight, ArrowUp, CheckCircle2, Folder, FolderOpen, Info, RefreshCw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import {
  browseCloudFolder,
  extractErrorMessage,
  planMigration,
  startMigration,
  type AccountRecord,
  type CloudItem,
  type MigrationConflictPolicy,
  type MigrationPlanPreview,
  type ProviderKind,
} from "@/lib/tauri";
import { formatBytes } from "@/lib/utils";

interface MigrationWizardViewProps {
  accounts: AccountRecord[];
  onMigrationStarted?: () => Promise<void>;
}

const PROVIDERS: Array<{ id: ProviderKind; label: string }> = [
  { id: "onedrive", label: "Microsoft OneDrive" },
  { id: "gdrive", label: "Google Drive" },
  { id: "mega", label: "MEGA" },
];

interface FolderBrowserProps {
  accountId: string;
  selectedPath: string;
  onSelectPath: (path: string) => void;
}

function InlineFolderBrowser({ accountId, selectedPath, onSelectPath }: FolderBrowserProps) {
  const [open, setOpen] = useState(false);
  const [browsePath, setBrowsePath] = useState("/");
  const [folders, setFolders] = useState<CloudItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [browseError, setBrowseError] = useState<string | null>(null);

  const loadDir = useCallback(
    async (targetPath: string) => {
      if (!accountId) return;
      setLoading(true);
      setBrowseError(null);
      try {
        const page = await browseCloudFolder(accountId, targetPath);
        setFolders(page.items.filter((item) => item.isDir));
        setBrowsePath(targetPath);
      } catch (err) {
        setBrowseError(extractErrorMessage(err, "Failed to load folders"));
      } finally {
        setLoading(false);
      }
    },
    [accountId]
  );

  useEffect(() => {
    if (open && accountId) {
      void loadDir("/");
    }
  }, [open, accountId, loadDir]);

  function goUp() {
    if (browsePath === "/") return;
    const parts = browsePath.split("/").filter(Boolean);
    parts.pop();
    const parent = parts.length === 0 ? "/" : `/${parts.join("/")}`;
    void loadDir(parent);
  }

  return (
    <div className="space-y-2">
      <div className="flex items-center gap-2">
        <Button
          type="button"
          variant="secondary"
          size="sm"
          disabled={!accountId}
          onClick={() => setOpen((prev) => !prev)}
        >
          <FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />
          {open ? "Hide Folder Browser" : "Browse Folders"}
        </Button>
        {open ? (
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={loading}
            onClick={() => onSelectPath(browsePath)}
          >
            Use Current ({browsePath})
          </Button>
        ) : null}
      </div>

      {open ? (
        <div className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-3 space-y-2">
          <div className="flex items-center justify-between gap-2 text-xs text-[var(--text-muted)]">
            <span className="truncate font-mono">Browsing: {browsePath}</span>
            <div className="flex items-center gap-1.5">
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={loading || browsePath === "/"}
                onClick={goUp}
              >
                <ArrowUp className="h-3 w-3" aria-hidden="true" />
                Up
              </Button>
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={loading}
                onClick={() => void loadDir(browsePath)}
              >
                <RefreshCw className="h-3 w-3" aria-hidden="true" />
                Refresh
              </Button>
            </div>
          </div>

          {browseError ? <p className="text-xs text-red-500">{browseError}</p> : null}

          {loading ? (
            <p className="text-xs text-[var(--text-muted)] py-2">Loading folders...</p>
          ) : folders.length === 0 ? (
            <p className="text-xs text-[var(--text-muted)] py-2">
              No subfolders in {browsePath}. Selected path: {selectedPath || "/"}
            </p>
          ) : (
            <ul className="max-h-44 overflow-y-auto divide-y divide-[var(--border-subtle)]">
              {folders.map((folder) => (
                <li key={folder.id} className="flex items-center justify-between py-1.5 text-xs">
                  <button
                    type="button"
                    onClick={() => {
                      onSelectPath(folder.path);
                      void loadDir(folder.path);
                    }}
                    className="flex items-center gap-2 text-left hover:underline cursor-pointer"
                  >
                    <Folder className="h-3.5 w-3.5 text-[var(--accent-primary)] shrink-0" />
                    <span className="truncate font-medium">{folder.name}</span>
                  </button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => onSelectPath(folder.path)}
                  >
                    Select
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </div>
      ) : null}
    </div>
  );
}

export function MigrationWizardView({ accounts, onMigrationStarted }: MigrationWizardViewProps) {
  const defaultSourceProvider = accounts[0]?.provider ?? "onedrive";
  const defaultDestProvider =
    accounts.find((a) => a.provider !== defaultSourceProvider)?.provider ??
    accounts[0]?.provider ??
    "gdrive";

  const [step, setStep] = useState(1);
  const [sourceProvider, setSourceProvider] = useState<ProviderKind>(defaultSourceProvider);
  const [sourceAccountId, setSourceAccountId] = useState("");
  const [sourcePath, setSourcePath] = useState("/");
  const [destProvider, setDestProvider] = useState<ProviderKind>(defaultDestProvider);
  const [destAccountId, setDestAccountId] = useState("");
  const [destPath, setDestPath] = useState("/");
  const [conflictPolicy, setConflictPolicy] = useState<MigrationConflictPolicy>("skip");
  const [preview, setPreview] = useState<MigrationPlanPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const sourceAccounts = accounts.filter((a) => a.provider === sourceProvider);
  const destAccounts = accounts.filter((a) => a.provider === destProvider);

  useEffect(() => {
    if (sourceAccounts.length === 0) {
      if (sourceAccountId !== "") setSourceAccountId("");
      return;
    }
    if (!sourceAccounts.some((a) => a.id === sourceAccountId)) {
      setSourceAccountId(sourceAccounts[0]?.id ?? "");
    }
  }, [sourceAccounts, sourceAccountId]);

  useEffect(() => {
    if (destAccounts.length === 0) {
      if (destAccountId !== "") setDestAccountId("");
      return;
    }
    if (!destAccounts.some((a) => a.id === destAccountId)) {
      const alternate = destAccounts.find((a) => a.id !== sourceAccountId);
      setDestAccountId((alternate ?? destAccounts[0])?.id ?? "");
    }
  }, [destAccounts, destAccountId, sourceAccountId]);

  async function handleGeneratePreview() {
    setError(null);
    setLoading(true);
    try {
      const result = await planMigration({
        sourceAccountId,
        sourcePath: sourcePath.trim() || "/",
        destinationAccountId: destAccountId,
        destinationPath: destPath.trim() || "/",
        conflictPolicy,
      });
      setPreview(result);
      setStep(7);
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to generate migration plan"));
    } finally {
      setLoading(false);
    }
  }

  async function handleStartMigration() {
    setLoading(true);
    setError(null);
    try {
      await startMigration({
        sourceAccountId,
        sourcePath: sourcePath.trim() || "/",
        destinationAccountId: destAccountId,
        destinationPath: destPath.trim() || "/",
        conflictPolicy,
      });
      if (onMigrationStarted) {
        await onMigrationStarted();
      }
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to start migration"));
    } finally {
      setLoading(false);
    }
  }

  if (accounts.length === 0) {
    return (
      <Card>
        <CardContent className="pt-6">
          <EmptyState
            icon={ArrowRight}
            title="Connect cloud accounts first"
            description="At least one connected cloud account is required to plan a migration."
          />
        </CardContent>
      </Card>
    );
  }

  const canAdvance =
    (step === 2 ? Boolean(sourceAccountId) : true) &&
    (step === 5 ? Boolean(destAccountId) : true);

  const sourceAccountLabel =
    accounts.find((a) => a.id === sourceAccountId)?.displayName ?? sourceProvider;
  const destAccountLabel =
    accounts.find((a) => a.id === destAccountId)?.displayName ?? destProvider;

  return (
    <div className="max-w-3xl space-y-6">
      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <div>
            <CardTitle>New Migration Wizard</CardTitle>
            <CardDescription>Step {step} of 8</CardDescription>
          </div>
          <Badge variant="accent">Safe Non-Destructive Copy</Badge>
        </CardHeader>
        <CardContent className="space-y-4">
          {step === 1 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 1: Choose Source Provider</p>
              <div className="grid gap-2 sm:grid-cols-3">
                {PROVIDERS.map((p) => {
                  const count = accounts.filter((a) => a.provider === p.id).length;
                  return (
                    <Button
                      key={p.id}
                      variant={sourceProvider === p.id ? "default" : "secondary"}
                      onClick={() => {
                        setSourceProvider(p.id);
                        setSourceAccountId("");
                        setError(null);
                      }}
                    >
                      {p.label} ({count})
                    </Button>
                  );
                })}
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 2: Choose Source Account</p>
              {sourceAccounts.length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">
                  No connected {sourceProvider} accounts found. Go back to pick a connected provider
                  or connect an account in Cloud Accounts.
                </p>
              ) : (
                <select
                  aria-label="Source account"
                  value={sourceAccountId}
                  onChange={(e) => setSourceAccountId(e.target.value)}
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
                >
                  {sourceAccounts.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.displayName} ({a.accountIdentifier})
                    </option>
                  ))}
                </select>
              )}
            </div>
          )}

          {step === 3 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 3: Select Source Folder</p>
              <input
                type="text"
                value={sourcePath}
                onChange={(e) => setSourcePath(e.target.value)}
                placeholder="/Documents"
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
              />
              <InlineFolderBrowser
                accountId={sourceAccountId}
                selectedPath={sourcePath}
                onSelectPath={setSourcePath}
              />
            </div>
          )}

          {step === 4 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 4: Choose Destination Provider</p>
              <div className="grid gap-2 sm:grid-cols-3">
                {PROVIDERS.map((p) => {
                  const count = accounts.filter((a) => a.provider === p.id).length;
                  return (
                    <Button
                      key={p.id}
                      variant={destProvider === p.id ? "default" : "secondary"}
                      onClick={() => {
                        setDestProvider(p.id);
                        setDestAccountId("");
                        setError(null);
                      }}
                    >
                      {p.label} ({count})
                    </Button>
                  );
                })}
              </div>
            </div>
          )}

          {step === 5 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 5: Choose Destination Account</p>
              {destAccounts.length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">
                  No connected {destProvider} accounts found. Go back to pick a connected provider
                  or connect an account in Cloud Accounts.
                </p>
              ) : (
                <select
                  aria-label="Destination account"
                  value={destAccountId}
                  onChange={(e) => setDestAccountId(e.target.value)}
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
                >
                  {destAccounts.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.displayName} ({a.accountIdentifier})
                    </option>
                  ))}
                </select>
              )}
            </div>
          )}

          {step === 6 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 6: Destination Folder & Existing File Policy</p>
              <input
                type="text"
                value={destPath}
                onChange={(e) => setDestPath(e.target.value)}
                placeholder="/Backups"
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
              />
              <InlineFolderBrowser
                accountId={destAccountId}
                selectedPath={destPath}
                onSelectPath={setDestPath}
              />
              <select
                aria-label="Conflict policy"
                value={conflictPolicy}
                onChange={(e) => setConflictPolicy(e.target.value as MigrationConflictPolicy)}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
              >
                <option value="skip">Skip existing destination files (Safe default)</option>
                <option value="keep_both">Keep both versions</option>
                <option value="replace">Replace existing destination files</option>
              </select>
            </div>
          )}

          {step === 7 && preview && (
            <div className="space-y-3 text-sm">
              <p className="font-medium">Step 7: Review Migration Preview</p>
              <div className="grid grid-cols-3 gap-3 rounded-lg border border-[var(--border-subtle)] p-3">
                <div>
                  <p className="text-xs text-[var(--text-muted)]">Files</p>
                  <p className="font-semibold">{preview.totalFiles}</p>
                </div>
                <div>
                  <p className="text-xs text-[var(--text-muted)]">Estimated Size</p>
                  <p className="font-semibold">{formatBytes(preview.totalBytes)}</p>
                </div>
                <div>
                  <p className="text-xs text-[var(--text-muted)]">Existing Conflicts</p>
                  <p className="font-semibold">{preview.existingDestinationCount}</p>
                </div>
              </div>
              {preview.warnings.length > 0 ? (
                <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 p-2.5 text-xs text-amber-500 space-y-1">
                  {preview.warnings.map((w, i) => (
                    <p key={i}>{w}</p>
                  ))}
                </div>
              ) : null}
              {preview.items.length > 0 ? (
                <div className="rounded-lg border border-[var(--border-subtle)] p-2.5 space-y-1">
                  <p className="text-xs font-medium text-[var(--text-muted)]">
                    Sample files ({Math.min(preview.items.length, 5)} of {preview.items.length})
                  </p>
                  <ul className="space-y-0.5 text-xs">
                    {preview.items.slice(0, 5).map((item) => (
                      <li key={item.relativePath} className="flex justify-between gap-2">
                        <span className="truncate font-mono">{item.relativePath}</span>
                        <span className="shrink-0 text-[var(--text-muted)]">
                          {formatBytes(item.sizeBytes)}
                        </span>
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
              <p className="flex items-start gap-2 text-xs text-[var(--text-muted)]">
                <Info className="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
                <span>{preview.relayNotice}</span>
              </p>
            </div>
          )}

          {step === 8 && (
            <div className="space-y-3 text-sm">
              <p className="flex items-center gap-2 font-medium text-emerald-500">
                <CheckCircle2 className="h-4 w-4" />
                Step 8: Ready to Execute
              </p>
              <div className="rounded-lg border border-[var(--border-subtle)] p-3 text-xs space-y-1">
                <p>
                  <span className="text-[var(--text-muted)]">From:</span> {sourceAccountLabel} (
                  {sourcePath.trim() || "/"})
                </p>
                <p>
                  <span className="text-[var(--text-muted)]">To:</span> {destAccountLabel} (
                  {destPath.trim() || "/"})
                </p>
                <p>
                  <span className="text-[var(--text-muted)]">Files:</span>{" "}
                  {preview?.totalFiles ?? 0} ({formatBytes(preview?.totalBytes ?? 0)})
                </p>
                <p>
                  <span className="text-[var(--text-muted)]">Conflict policy:</span> {conflictPolicy}
                </p>
              </div>
            </div>
          )}

          {error ? <p className="text-xs text-red-500">{error}</p> : null}

          <div className="flex items-center justify-between pt-2">
            <Button
              variant="secondary"
              disabled={step <= 1 || loading}
              onClick={() => {
                setError(null);
                setStep((s) => Math.max(1, s - 1));
              }}
            >
              Back
            </Button>
            {step === 6 ? (
              <Button
                disabled={loading || !sourceAccountId || !destAccountId}
                onClick={() => void handleGeneratePreview()}
              >
                {loading ? "Scanning..." : "Preview Migration"}
              </Button>
            ) : step < 8 ? (
              <Button
                disabled={!canAdvance}
                onClick={() => {
                  setError(null);
                  setStep((s) => Math.min(8, s + 1));
                }}
              >
                Next
              </Button>
            ) : (
              <Button
                disabled={loading || !sourceAccountId || !destAccountId}
                onClick={() => void handleStartMigration()}
              >
                {loading ? "Starting..." : "Confirm & Start Migration"}
              </Button>
            )}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
