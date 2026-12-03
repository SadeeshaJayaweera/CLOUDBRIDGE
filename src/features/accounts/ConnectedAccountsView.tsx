import { useState } from "react";
import { Cloud, RefreshCw, ShieldAlert, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import type { AccountRecord, ProviderCapabilities } from "@/lib/tauri";

interface ConnectedAccountsViewProps {
  accounts: AccountRecord[];
  capabilities: ProviderCapabilities[];
  onConnectMega: (email: string, password: string) => Promise<void>;
  onValidate: (accountId: string) => Promise<void>;
  onDisconnect: (accountId: string) => Promise<void>;
}

export function ConnectedAccountsView({
  accounts,
  capabilities,
  onConnectMega,
  onValidate,
  onDisconnect,
}: ConnectedAccountsViewProps) {
  const [megaEmail, setMegaEmail] = useState("");
  const [megaPassword, setMegaPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleMegaSubmit(event: React.FormEvent) {
    event.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await onConnectMega(megaEmail, megaPassword);
      setMegaEmail("");
      setMegaPassword("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to connect MEGA account");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-6">
      <Card>
        <CardHeader>
          <CardTitle>Connected Cloud Accounts</CardTitle>
          <CardDescription>
            Credentials are stored in macOS Keychain or Windows Credential Manager.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {accounts.length === 0 ? (
            <EmptyState
              icon={Cloud}
              title="No accounts connected"
              description="Connect a MEGA, Microsoft OneDrive, or Google Drive account below to browse files and plan migrations."
            />
          ) : (
            <ul className="divide-y divide-[var(--border-subtle)]">
              {accounts.map((acct) => (
                <li
                  key={acct.id}
                  className="flex flex-wrap items-center justify-between gap-4 py-3"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <p className="font-medium text-sm text-[var(--text-primary)]">
                        {acct.displayName}
                      </p>
                      <Badge variant="accent">{acct.provider}</Badge>
                      <Badge variant={acct.status === "connected" ? "success" : "warning"}>
                        {acct.status}
                      </Badge>
                    </div>
                    <p className="text-xs text-[var(--text-muted)]">{acct.accountIdentifier}</p>
                  </div>
                  <div className="flex items-center gap-2">
                    <Button
                      variant="secondary"
                      size="sm"
                      onClick={() => void onValidate(acct.id)}
                    >
                      <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
                      Validate
                    </Button>
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => void onDisconnect(acct.id)}
                    >
                      <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                      Disconnect
                    </Button>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </CardContent>
      </Card>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Connect MEGA Account</CardTitle>
            <CardDescription>
              Password is obscured with Rclone and stored exclusively in your OS keyring.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={(e) => void handleMegaSubmit(e)} className="space-y-3">
              <div>
                <label
                  htmlFor="mega-email"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  MEGA Email
                </label>
                <input
                  id="mega-email"
                  type="email"
                  required
                  value={megaEmail}
                  onChange={(e) => setMegaEmail(e.target.value)}
                  placeholder="you@example.com"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              <div>
                <label
                  htmlFor="mega-password"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  MEGA Password
                </label>
                <input
                  id="mega-password"
                  type="password"
                  required
                  value={megaPassword}
                  onChange={(e) => setMegaPassword(e.target.value)}
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              {error ? <p className="text-xs text-red-500">{error}</p> : null}
              <Button type="submit" disabled={busy}>
                {busy ? "Validating..." : "Connect MEGA"}
              </Button>
            </form>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Provider Capabilities & Limitations</CardTitle>
            <CardDescription>
              Reported directly by the Rust provider registry.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            {capabilities.length === 0 ? (
              <p className="text-xs text-[var(--text-muted)]">
                Launch the desktop app to inspect live provider capabilities.
              </p>
            ) : (
              capabilities.map((cap) => (
                <div
                  key={cap.provider}
                  className="rounded-lg border border-[var(--border-subtle)] p-3 text-xs space-y-1.5"
                >
                  <div className="flex items-center justify-between">
                    <span className="font-semibold text-[var(--text-primary)]">
                      {cap.displayName}
                    </span>
                    <div className="flex gap-1.5">
                      <Badge variant={cap.supportsOauthPkce ? "success" : "neutral"}>
                        {cap.supportsOauthPkce ? "OAuth PKCE" : "Keyring Auth"}
                      </Badge>
                      <Badge variant={cap.supportsBidirectionalSync ? "accent" : "warning"}>
                        {cap.supportsBidirectionalSync ? "Bi-Sync Ready" : "One-Way Only"}
                      </Badge>
                    </div>
                  </div>
                  {cap.limitations.map((lim) => (
                    <p key={lim} className="flex items-start gap-1.5 text-[var(--text-muted)]">
                      <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-500" />
                      <span>{lim}</span>
                    </p>
                  ))}
                </div>
              ))
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
