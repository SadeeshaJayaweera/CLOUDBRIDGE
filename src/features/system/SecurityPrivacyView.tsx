import { Lock, ShieldCheck, KeyRound, EyeOff } from "lucide-react";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

const GUARANTEES = [
  {
    icon: KeyRound,
    title: "OS-Backed Credential Storage",
    description:
      "OAuth tokens and provider credentials are stored in macOS Keychain or Windows Credential Manager—never in SQLite or frontend storage.",
  },
  {
    icon: Lock,
    title: "Strict IPC & Process Boundaries",
    description:
      "The UI cannot execute shell commands or read raw tokens. All inputs are validated in Rust before invoking the Rclone sidecar.",
  },
  {
    icon: ShieldCheck,
    title: "Safe Transfer Defaults",
    description:
      "Normal migrations never delete source files. Synchronization never silently propagates deletions.",
  },
  {
    icon: EyeOff,
    title: "Privacy-First Local Operation",
    description:
      "No CloudBridge account, no central server, no mandatory telemetry, and no collection of file names or contents.",
  },
];

export function SecurityPrivacyView() {
  return (
    <div className="grid gap-4 md:grid-cols-2">
      {GUARANTEES.map((item) => {
        const Icon = item.icon;
        return (
          <Card key={item.title}>
            <CardHeader className="flex flex-row items-start gap-3 space-y-0">
              <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-[var(--accent-soft)] text-[var(--accent-primary)]">
                <Icon className="h-4 w-4" aria-hidden="true" />
              </div>
              <div>
                <CardTitle>{item.title}</CardTitle>
                <CardDescription className="mt-1">{item.description}</CardDescription>
              </div>
            </CardHeader>
          </Card>
        );
      })}
      <Card className="md:col-span-2">
        <CardHeader>
          <CardTitle>Cross-Provider Transfer Transparency</CardTitle>
        </CardHeader>
        <CardContent>
          <p className="text-sm leading-relaxed text-[var(--text-secondary)]">
            When transferring files between different cloud providers (such as OneDrive to Google
            Drive), data streams through your computer&apos;s internet connection via the embedded
            Rclone engine without requiring full-file local disk staging. CloudBridge never claims
            direct server-to-server transfers across different providers.
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
