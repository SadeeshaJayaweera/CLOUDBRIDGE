import { useState } from "react";
import { ArrowRight, CheckCircle2, Info } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import {
  planMigration,
  startMigration,
  type AccountRecord,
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

export function MigrationWizardView({ accounts, onMigrationStarted }: MigrationWizardViewProps) {
  const [step, setStep] = useState(1);
  const [sourceProvider, setSourceProvider] = useState<ProviderKind>("onedrive");
  const [sourceAccountId, setSourceAccountId] = useState("");
  const [sourcePath, setSourcePath] = useState("/");
  const [destProvider, setDestProvider] = useState<ProviderKind>("gdrive");
  const [destAccountId, setDestAccountId] = useState("");
  const [destPath, setDestPath] = useState("/");
  const [conflictPolicy, setConflictPolicy] = useState<MigrationConflictPolicy>("skip");
  const [preview, setPreview] = useState<MigrationPlanPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const sourceAccounts = accounts.filter((a) => a.provider === sourceProvider);
  const destAccounts = accounts.filter((a) => a.provider === destProvider);

  async function handleGeneratePreview() {
    setError(null);
    setLoading(true);
    try {
      const result = await planMigration({
        sourceAccountId,
        sourcePath,
        destinationAccountId: destAccountId,
        destinationPath: destPath,
        conflictPolicy,
      });
      setPreview(result);
      setStep(7);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to generate migration plan");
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
                {PROVIDERS.map((p) => (
                  <Button
                    key={p.id}
                    variant={sourceProvider === p.id ? "default" : "secondary"}
                    onClick={() => {
                      setSourceProvider(p.id);
                      setSourceAccountId("");
                    }}
                  >
                    {p.label}
                  </Button>
                ))}
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 2: Choose Source Account</p>
              {sourceAccounts.length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">
                  No connected {sourceProvider} accounts found.
                </p>
              ) : (
                <select
                  aria-label="Source account"
                  value={sourceAccountId}
                  onChange={(e) => setSourceAccountId(e.target.value)}
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
                >
                  <option value="">Select an account...</option>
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
            </div>
          )}

          {step === 4 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 4: Choose Destination Provider</p>
              <div className="grid gap-2 sm:grid-cols-3">
                {PROVIDERS.map((p) => (
                  <Button
                    key={p.id}
                    variant={destProvider === p.id ? "default" : "secondary"}
                    onClick={() => {
                      setDestProvider(p.id);
                      setDestAccountId("");
                    }}
                  >
                    {p.label}
                  </Button>
                ))}
              </div>
            </div>
          )}

          {step === 5 && (
            <div className="space-y-3">
              <p className="text-sm font-medium">Step 5: Choose Destination Account</p>
              {destAccounts.length === 0 ? (
                <p className="text-xs text-[var(--text-muted)]">
                  No connected {destProvider} accounts found.
                </p>
              ) : (
                <select
                  aria-label="Destination account"
                  value={destAccountId}
                  onChange={(e) => setDestAccountId(e.target.value)}
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm"
                >
                  <option value="">Select an account...</option>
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
              <p className="text-xs text-[var(--text-muted)]">
                Transfer execution, live progress, pause/resume, and recovery are implemented in
                Milestone 3.
              </p>
            </div>
          )}

          {error ? <p className="text-xs text-red-500">{error}</p> : null}

          <div className="flex items-center justify-between pt-2">
            <Button
              variant="secondary"
              disabled={step <= 1}
              onClick={() => setStep((s) => Math.max(1, s - 1))}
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
              <Button onClick={() => setStep((s) => Math.min(8, s + 1))}>Next</Button>
            ) : (
              <Button
                disabled={loading || !sourceAccountId || !destAccountId}
                onClick={() => {
                  setLoading(true);
                  setError(null);
                  void startMigration({
                    sourceAccountId,
                    sourcePath,
                    destinationAccountId: destAccountId,
                    destinationPath: destPath,
                    conflictPolicy,
                  })
                    .then(async () => {
                      if (onMigrationStarted) {
                        await onMigrationStarted();
                      }
                    })
                    .catch((err) =>
                      setError(err instanceof Error ? err.message : "Failed to start migration")
                    )
                    .finally(() => setLoading(false));
                }}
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
