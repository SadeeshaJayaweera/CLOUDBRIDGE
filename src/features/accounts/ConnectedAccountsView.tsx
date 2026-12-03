import { useEffect, useState } from "react";
import { Cloud, ExternalLink, Lock, RefreshCw, ShieldAlert, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { EmptyState } from "@/components/ui/empty-state";
import {
  extractErrorMessage,
  getSetting,
  isTauriRuntime,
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
  const [oneDriveClientId, setOneDriveClientId] = useState("");
  const [oneDriveBusy, setOneDriveBusy] = useState(false);
  const [oneDriveError, setOneDriveError] = useState<string | null>(null);

  const [gdriveClientId, setGdriveClientId] = useState("");
  const [gdriveClientSecret, setGdriveClientSecret] = useState("");
  const [gdriveBusy, setGdriveBusy] = useState(false);
  const [gdriveError, setGdriveError] = useState<string | null>(null);

  const [megaEmail, setMegaEmail] = useState("");
  const [megaPassword, setMegaPassword] = useState("");
  const [megaBusy, setMegaBusy] = useState(false);
  const [megaError, setMegaError] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    void getSetting("oauth.onedrive.client_id").then((v) => {
      if (v) setOneDriveClientId(v);
    });
    void getSetting("oauth.gdrive.client_id").then((v) => {
      if (v) setGdriveClientId(v);
    });
  }, []);

  async function handleOneDriveSignIn(event: React.FormEvent) {
    event.preventDefault();
    setOneDriveError(null);
    setOneDriveBusy(true);
    try {
      await onConnectOAuth("onedrive", oneDriveClientId);
    } catch (err) {
      setOneDriveError(extractErrorMessage(err, "Failed to sign in with OneDrive"));
    } finally {
      setOneDriveBusy(false);
    }
  }

  async function handleGoogleDriveSignIn(event: React.FormEvent) {
    event.preventDefault();
    setGdriveError(null);
    setGdriveBusy(true);
    try {
      await onConnectOAuth("gdrive", gdriveClientId, gdriveClientSecret || undefined);
      setGdriveClientSecret("");
    } catch (err) {
      setGdriveError(extractErrorMessage(err, "Failed to sign in with Google Drive"));
    } finally {
      setGdriveBusy(false);
    }
  }

  async function handleMegaSubmit(event: React.FormEvent) {
    event.preventDefault();
    setMegaError(null);
    setMegaBusy(true);
    try {
      await onConnectMega(megaEmail, megaPassword);
      setMegaEmail("");
      setMegaPassword("");
    } catch (err) {
      setMegaError(extractErrorMessage(err, "Failed to connect MEGA account"));
    } finally {
      setMegaBusy(false);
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
              description="Sign in with Microsoft OneDrive, Google Drive, or MEGA below to browse files and migrate data."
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

      <div className="grid gap-6 lg:grid-cols-3">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Cloud className="h-4 w-4 text-sky-500" aria-hidden="true" />
              Microsoft OneDrive
            </CardTitle>
            <CardDescription>
              Browser OAuth 2.0 + PKCE sign-in via Microsoft Entra.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={(e) => void handleOneDriveSignIn(e)} className="space-y-3">
              <div>
                <label
                  htmlFor="onedrive-client-id"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  App Client ID
                </label>
                <input
                  id="onedrive-client-id"
                  type="text"
                  value={oneDriveClientId}
                  onChange={(e) => setOneDriveClientId(e.target.value)}
                  placeholder="Optional — leave blank for 1-click sign-in"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              {oneDriveError ? <p className="text-xs text-red-500">{oneDriveError}</p> : null}
              <Button type="submit" className="w-full" disabled={oneDriveBusy}>
                <ExternalLink className="h-3.5 w-3.5" aria-hidden="true" />
                {oneDriveBusy ? "Waiting for Microsoft..." : "Sign in with OneDrive"}
              </Button>
              <details className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-2.5 text-xs text-[var(--text-muted)]">
                <summary className="cursor-pointer font-medium text-[var(--text-secondary)]">
                  How to get your OneDrive Client ID
                </summary>
                <ol className="mt-2 list-decimal space-y-1 pl-4">
                  <li>Open Azure Portal → Microsoft Entra ID → App registrations → New registration.</li>
                  <li>Set Supported account types to Personal Microsoft accounts (or Multitenant + Personal).</li>
                  <li>Add Redirect URI: Mobile and desktop applications → <code>http://localhost</code> (or <code>http://127.0.0.1</code>).</li>
                  <li>Copy the Application (client) ID and paste it above.</li>
                </ol>
              </details>
            </form>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Cloud className="h-4 w-4 text-emerald-500" aria-hidden="true" />
              Google Drive
            </CardTitle>
            <CardDescription>
              Browser OAuth 2.0 + PKCE sign-in via Google Cloud.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={(e) => void handleGoogleDriveSignIn(e)} className="space-y-3">
              <div>
                <label
                  htmlFor="gdrive-client-id"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  OAuth Client ID
                </label>
                <input
                  id="gdrive-client-id"
                  type="text"
                  value={gdriveClientId}
                  onChange={(e) => setGdriveClientId(e.target.value)}
                  placeholder="Optional — leave blank for 1-click sign-in"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              <div>
                <label
                  htmlFor="gdrive-client-secret"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  Client Secret (if Desktop/Web client requires it)
                </label>
                <input
                  id="gdrive-client-secret"
                  type="password"
                  value={gdriveClientSecret}
                  onChange={(e) => setGdriveClientSecret(e.target.value)}
                  placeholder="Optional"
                  className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-2 text-sm text-[var(--text-primary)]"
                />
              </div>
              {gdriveError ? <p className="text-xs text-red-500">{gdriveError}</p> : null}
              <Button type="submit" className="w-full" disabled={gdriveBusy}>
                <ExternalLink className="h-3.5 w-3.5" aria-hidden="true" />
                {gdriveBusy ? "Waiting for Google..." : "Sign in with Google Drive"}
              </Button>
              <details className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-2.5 text-xs text-[var(--text-muted)]">
                <summary className="cursor-pointer font-medium text-[var(--text-secondary)]">
                  How to get your Google Drive Client ID
                </summary>
                <ol className="mt-2 list-decimal space-y-1 pl-4">
                  <li>Open Google Cloud Console → APIs &amp; Services → Enable the Google Drive API.</li>
                  <li>Configure OAuth consent screen (External) and add your email under Test users.</li>
                  <li>Create Credentials → OAuth client ID → Application type: Desktop app.</li>
                  <li>Copy the Client ID (and Client Secret if prompted) and paste above.</li>
                </ol>
              </details>
            </form>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Lock className="h-4 w-4 text-red-500" aria-hidden="true" />
              MEGA
            </CardTitle>
            <CardDescription>
              Obscured via Rclone and stored exclusively in your OS keyring.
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
              {megaError ? <p className="text-xs text-red-500">{megaError}</p> : null}
              <Button type="submit" className="w-full" disabled={megaBusy}>
                {megaBusy ? "Validating..." : "Sign in with MEGA"}
              </Button>
              <details className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-2.5 text-xs text-[var(--text-muted)]">
                <summary className="cursor-pointer font-medium text-[var(--text-secondary)]">
                  MEGA connection notes
                </summary>
                <ul className="mt-2 list-disc space-y-1 pl-4">
                  <li>Enter your MEGA account email and password directly (no API key required).</li>
                  <li>If 2FA is enabled on MEGA, disable 2FA or use a dedicated migration account, as Rclone&apos;s MEGA backend does not prompt interactively for TOTP codes here.</li>
                </ul>
              </details>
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
