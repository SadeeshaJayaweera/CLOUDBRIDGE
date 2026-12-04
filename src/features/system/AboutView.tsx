import cloudBridgeLogo from "@/assets/cloudbridge-logo.png";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { AppInfo } from "@/lib/tauri";

interface AboutViewProps {
  appInfo: AppInfo | null;
}

export function AboutView({ appInfo }: AboutViewProps) {
  return (
    <div className="max-w-2xl space-y-4">
      <Card>
        <CardHeader>
          <div className="flex items-center justify-between gap-4">
            <div className="flex items-center gap-3">
              <img
                src={cloudBridgeLogo}
                alt="CloudBridge logo"
                className="h-11 w-11 shrink-0 rounded-xl shadow-sm"
              />
              <div>
                <CardTitle className="text-base">CloudBridge</CardTitle>
                <CardDescription>Move your cloud. Your way.</CardDescription>
              </div>
            </div>
            <Badge variant="accent">v{appInfo?.version ?? "0.1.0"}</Badge>
          </div>
        </CardHeader>
        <CardContent className="space-y-3 text-sm text-[var(--text-secondary)]">
          <p>
            CloudBridge is a free, open-source, privacy-first desktop application for migrating and
            synchronizing files across cloud storage providers without subscriptions or central
            servers.
          </p>
          <dl className="grid grid-cols-2 gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface-muted)]/50 p-3 text-xs">
            <div>
              <dt className="text-[var(--text-muted)]">Platform</dt>
              <dd className="font-medium text-[var(--text-primary)]">
                {appInfo?.platform ?? "desktop"}
              </dd>
            </div>
            <div>
              <dt className="text-[var(--text-muted)]">License</dt>
              <dd className="font-medium text-[var(--text-primary)]">MIT License</dd>
            </div>
          </dl>
        </CardContent>
      </Card>
    </div>
  );
}
