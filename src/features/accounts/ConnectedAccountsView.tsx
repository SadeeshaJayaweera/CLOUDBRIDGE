import { useState } from "react";
import { Cloud, RefreshCw, ShieldAlert, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import {
  extractErrorMessage,
  type AccountRecord,
  type ProviderCapabilities,
} from "@/lib/tauri";

interface ConnectedAccountsViewProps {
  accounts: AccountRecord[];
  capabilities: ProviderCapabilities[];
  onConnectOAuth: (
    provider: "onedrive" | "gdrive",
    clientId: string,
    clientSecret?: string
  ) => Promise<void>;
  onConnectMega: (email: string, password: string) => Promise<void>;
  onValidate: (accountId: string) => Promise<void>;
  onDisconnect: (accountId: string) => Promise<void>;
}

export function ConnectedAccountsView({
  accounts,
  capabilities,
  onConnectOAuth,
  onConnectMega,
  onValidate,
  onDisconnect,
}: ConnectedAccountsViewProps) {
  const [megaEmail, setMegaEmail] = useState("");
  const [megaPassword, setMegaPassword] = useState("");
  const [oauthProvider, setOauthProvider] = useState<"onedrive" | "gdrive">("onedrive");
  const [oauthClientId, setOauthClientId] = useState("");
  const [oauthClientSecret, setOauthClientSecret] = useState("");
  const [busy, setBusy] = useState(false);
  const [oauthBusy, setOauthBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [oauthError, setOauthError] = useState<string | null>(null);

  async function handleOAuthSubmit(event: React.FormEvent) {
    event.preventDefault();
    setOauthError(null);
    setOauthBusy(true);
    try {
      await onConnectOAuth(oauthProvider, oauthClientId, oauthClientSecret || undefined);
      setOauthClientId("");
      setOauthClientSecret("");
    } catch (err) {
      setOauthError(extractErrorMessage(err, "Failed to complete OAuth connection"));
    } finally {
      setOauthBusy(false);
    }
  }

  async function handleMegaSubmit(event: React.FormEvent) {
    event.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await onConnectMega(megaEmail, megaPassword);
      setMegaEmail("");
      setMegaPassword("");
    } catch (err) {
      setError(extractErrorMessage(err, "Failed to connect MEGA account"));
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
              description="Connect Microsoft OneDrive, Google Drive, or MEGA below to browse files and plan migrations."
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
            <CardTitle>Connect OneDrive or Google Drive (OAuth 2.0 + PKCE)</CardTitle>
            <CardDescription>
              Opens your browser for authorization and listens on a local loopback redirect
              (http://127.0.0.1:&lt;port&gt;/callback).
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={(e) => void handleOAuthSubmit(e)} className="space-y-3">
              <div>
                <label
                  htmlFor="oauth-provider"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  Provider
                </label>
                <select
                  id="oauth-provider"
                  value={oauthProvider}
                  onChange={(e) => setOauthProvider(e.target.value as "onedrive" | "gdrive")}
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm text-[var(--text-primary)]"
                >
                  <option value="onedrive">Microsoft OneDrive</option>
                  <option value="gdrive">Google Drive</option>
                </select>
              </div>
              <div>
                <label
                  htmlFor="oauth-client-id"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  OAuth Client ID
                </label>
                <input
                  id="oauth-client-id"
                  type="text"
                  required
                  value={oauthClientId}
                  onChange={(e) => setOauthClientId(e.target.value)}
                  placeholder="Enter your app Client ID"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              <div>
                <label
                  htmlFor="oauth-client-secret"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  Client Secret (optional — only if required by your OAuth app)
                </label>
                <input
                  id="oauth-client-secret"
                  type="password"
                  value={oauthClientSecret}
                  onChange={(e) => setOauthClientSecret(e.target.value)}
                  placeholder="Leave blank for native/PKCE public clients"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              {oauthError ? <p className="text-xs text-red-500">{oauthError}</p> : null}
              <Button type="submit" disabled={oauthBusy}>
                {oauthBusy ? "Waiting for Browser..." : "Authorize in Browser"}
              </Button>
            </form>
          </CardContent>
        </Card>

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
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Provider Capabilities & Limitations</CardTitle>
          <CardDescription>Reported directly by the Rust provider registry.</CardDescription>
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
  );
}
