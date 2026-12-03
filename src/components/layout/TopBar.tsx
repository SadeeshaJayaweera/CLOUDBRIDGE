import { Shield } from "lucide-react";
import { Badge } from "@/components/ui/badge";

interface TopBarProps {
  title: string;
  subtitle?: string;
  rightSlot?: React.ReactNode;
}

export function TopBar({ title, subtitle, rightSlot }: TopBarProps) {
  return (
    <header className="flex h-16 shrink-0 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface)]/80 px-6 backdrop-blur-sm">
      <div className="min-w-0">
        <h1 className="truncate text-lg font-semibold tracking-tight text-[var(--text-primary)]">
          {title}
        </h1>
        {subtitle ? (
          <p className="truncate text-xs text-[var(--text-muted)]">{subtitle}</p>
        ) : null}
      </div>

      <div className="flex items-center gap-3">
        <Badge variant="neutral" className="hidden sm:inline-flex">
          <Shield className="h-3 w-3 text-emerald-500" aria-hidden="true" />
          No CloudBridge Server
        </Badge>
        {rightSlot}
      </div>
    </header>
  );
}
