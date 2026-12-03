import { useEffect, useState } from "react";
import { CheckCircle2, Monitor, Moon, Sun } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { ThemePreference } from "@/hooks/useTheme";
import {
  checkRcloneStatus,
  getSetting,
  isTauriRuntime,
  setSetting,
  type RcloneStatus,
} from "@/lib/tauri";
import { cn } from "@/lib/utils";

interface SettingsViewProps {
  theme: ThemePreference;
  onThemeChange: (next: ThemePreference) => void;
}

const OPTIONS: Array<{ value: ThemePreference; label: string; description: string; icon: typeof Sun }> =
  [
    {
      value: "light",
      label: "Light",
      description: "Clean neutral daylight surface",
      icon: Sun,
    },
    {
      value: "dark",
      label: "Dark",
      description: "Deep navy low-glare surface",
      icon: Moon,
    },
    {
      value: "system",
      label: "System",
      description: "Follow macOS or Windows appearance",
      icon: Monitor,
    },
  ];

export function SettingsView({ theme, onThemeChange }: SettingsViewProps) {
  const [rcloneStatus, setRcloneStatus] = useState<RcloneStatus | null>(null);
  const [concurrency, setConcurrency] = useState("4");

  useEffect(() => {
    if (!isTauriRuntime()) return;
    void checkRcloneStatus()
      .then(setRcloneStatus)
      .catch(() => setRcloneStatus(null));
    void getSetting("transfer.concurrency")
      .then((v) => {
        if (v) setConcurrency(v);
      })
      .catch(() => undefined);
  }, []);

  function handleConcurrencyChange(val: string) {
    setConcurrency(val);
    if (isTauriRuntime()) {
      void setSetting("transfer.concurrency", val).catch(() => undefined);
    }
  }

  return (
    <div className="max-w-2xl space-y-6">
      <Card>
        <CardHeader>
          <CardTitle>Appearance</CardTitle>
          <CardDescription>
            Choose how CloudBridge looks. Preferences are persisted locally.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <div className="grid gap-3 sm:grid-cols-3" role="radiogroup" aria-label="Theme preference">
            {OPTIONS.map((option) => {
              const Icon = option.icon;
              const selected = theme === option.value;
              return (
                <button
                  key={option.value}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  onClick={() => onThemeChange(option.value)}
                  className={cn(
                    "flex flex-col items-start rounded-xl border p-4 text-left transition-colors cursor-pointer",
                    selected
                      ? "border-[var(--accent-primary)] bg-[var(--accent-soft)]"
                      : "border-[var(--border-subtle)] bg-[var(--bg-surface-muted)]/40 hover:bg-[var(--bg-surface-muted)]"
                  )}
                >
                  <Icon
                    className={cn(
                      "mb-2 h-4 w-4",
                      selected ? "text-[var(--accent-primary)]" : "text-[var(--text-muted)]"
                    )}
                    aria-hidden="true"
                  />
                  <span className="text-sm font-medium text-[var(--text-primary)]">
                    {option.label}
                  </span>
                  <span className="mt-0.5 text-xs text-[var(--text-muted)]">
                    {option.description}
                  </span>
                </button>
              );
            })}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Transfer Engine & Concurrency</CardTitle>
          <CardDescription>
            Configure parallel file transfers and inspect the bundled Rclone sidecar.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex items-center justify-between gap-4">
            <label htmlFor="concurrency-select" className="text-sm font-medium">
              Max Parallel Transfers
            </label>
            <select
              id="concurrency-select"
              value={concurrency}
              onChange={(e) => handleConcurrencyChange(e.target.value)}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] px-3 py-1.5 text-sm"
            >
              <option value="1">1 (Conservative)</option>
              <option value="2">2 (Balanced)</option>
              <option value="4">4 (Default)</option>
              <option value="8">8 (Fast)</option>
            </select>
          </div>

          <div className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-app)] p-3 text-xs space-y-1">
            <div className="flex items-center justify-between">
              <span className="font-medium text-[var(--text-primary)]">Rclone Sidecar</span>
              <Badge variant={rcloneStatus?.available ? "success" : "neutral"}>
                {rcloneStatus?.available ? (
                  <>
                    <CheckCircle2 className="h-3 w-3" /> Verified
                  </>
                ) : (
                  "Desktop Runtime Only"
                )}
              </Badge>
            </div>
            {rcloneStatus?.version ? (
              <p className="text-[var(--text-muted)]">{rcloneStatus.version}</p>
            ) : null}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
