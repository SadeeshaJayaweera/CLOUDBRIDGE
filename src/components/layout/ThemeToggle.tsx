import { Monitor, Moon, Sun } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { ThemePreference } from "@/hooks/useTheme";

interface ThemeToggleProps {
  preference: ThemePreference;
  onChange: (next: ThemePreference) => void;
}

const CYCLE: ThemePreference[] = ["system", "light", "dark"];

export function ThemeToggle({ preference, onChange }: ThemeToggleProps) {
  const next = CYCLE[(CYCLE.indexOf(preference) + 1) % CYCLE.length] ?? "system";
  const Icon = preference === "dark" ? Moon : preference === "light" ? Sun : Monitor;
  const label =
    preference === "dark"
      ? "Theme: Dark"
      : preference === "light"
        ? "Theme: Light"
        : "Theme: System";

  return (
    <Button
      variant="secondary"
      size="sm"
      onClick={() => onChange(next)}
      aria-label={`${label}. Click to switch theme`}
      title={label}
    >
      <Icon className="h-3.5 w-3.5" aria-hidden="true" />
      <span className="capitalize">{preference}</span>
    </Button>
  );
}
