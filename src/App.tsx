import { useState } from "react";
import { AppShell } from "@/components/layout/AppShell";
import { NAV_ITEMS, type AppRoute } from "@/types/navigation";

export default function App() {
  const [activeRoute, setActiveRoute] = useState<AppRoute>("dashboard");
  const currentItem = NAV_ITEMS.find((item) => item.id === activeRoute) ?? NAV_ITEMS[0]!;

  return (
    <AppShell
      activeRoute={activeRoute}
      onSelectRoute={setActiveRoute}
      title={currentItem.label}
      subtitle="Move your cloud. Your way."
    >
      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-6">
        <p className="text-sm text-[var(--text-secondary)]">
          Selected view: <span className="font-medium text-[var(--text-primary)]">{currentItem.label}</span>
        </p>
      </div>
    </AppShell>
  );
}
