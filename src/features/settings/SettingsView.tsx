import { Monitor, Moon, Sun } from "lucide-react";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { ThemePreference } from "@/hooks/useTheme";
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
    </div>
  );
}
