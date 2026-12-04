import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { ConnectedAccountsView } from "./features/accounts/ConnectedAccountsView";
import { CloudExplorerView } from "./features/explorer/CloudExplorerView";
import { MigrationWizardView } from "./features/migration/MigrationWizardView";
import { ConflictsView } from "./features/sync/ConflictsView";
import { SyncManagerView } from "./features/sync/SyncManagerView";
import { ActiveTransfersView } from "./features/transfers/ActiveTransfersView";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

describe("App dashboard, navigation, and theme", () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.documentElement.classList.remove("dark");
  });

  it("renders dashboard metrics and empty states without fake data", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: "Dashboard" })).toBeInTheDocument();
    expect(screen.getByText("Connected Accounts")).toBeInTheDocument();
    expect(screen.getByText("Total Bytes Transferred")).toBeInTheDocument();
    expect(screen.getByText("No cloud accounts connected")).toBeInTheDocument();
    expect(screen.getByText("No active sync profiles")).toBeInTheDocument();
  });

  it("switches and persists theme preference", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: /Settings/i }));
    const darkRadio = screen.getByRole("radio", { name: /Dark/i });
    fireEvent.click(darkRadio);

    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(window.localStorage.getItem("cloudbridge.theme")).toBe("dark");
  });

  it("renders dedicated sign-in cards for OneDrive, Google Drive, and MEGA", () => {
    render(
      <ConnectedAccountsView
        accounts={[]}
        capabilities={[]}
        onConnectOAuth={async () => undefined}
        onConnectMega={async () => undefined}
        onValidate={async () => undefined}
        onDisconnect={async () => undefined}
      />
    );
    expect(screen.getByRole("button", { name: /Sign in with OneDrive/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Sign in with Google Drive/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Sign in with MEGA/i })).toBeInTheDocument();
  });

  it("renders honest empty states for transfers, sync manager, and conflicts", () => {
    render(
      <>
        <ActiveTransfersView
          transfers={[]}
          onRefresh={async () => undefined}
          onPause={async () => undefined}
          onResume={async () => undefined}
          onCancel={async () => undefined}
        />
        <SyncManagerView
          accounts={[]}
          profiles={[]}
          onCreateProfile={async () => undefined}
          onToggleEnabled={async () => undefined}
          onRunNow={async () => undefined}
        />
        <ConflictsView conflicts={[]} onResolve={async () => undefined} />
      </>
    );

    expect(screen.getByText("No transfer jobs yet")).toBeInTheDocument();
    expect(screen.getByText("No synchronization profiles")).toBeInTheDocument();
    expect(screen.getByText("No pending conflicts")).toBeInTheDocument();
  });

  it("displays the real backend error in Cloud Explorer and never shows empty folder on error", async () => {
    const mockedInvoke = vi.mocked(invoke);
    mockedInvoke.mockRejectedValueOnce({
      code: "RCLONE_ERROR",
      message: "Google Drive 403 RATE_LIMIT_EXCEEDED",
    });

    render(
      <CloudExplorerView
        accounts={[
          {
            id: "acc-1",
            provider: "gdrive",
            displayName: "Bandara Wije",
            accountIdentifier: "bandara112wije@gmail.com",
            status: "connected",
            credentialRef: "acct_gdrive_1",
            lastValidatedAt: null,
            createdAt: "2026-12-04T00:00:00Z",
            updatedAt: "2026-12-04T00:00:00Z",
          },
        ]}
      />
    );

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent("Google Drive 403 RATE_LIMIT_EXCEEDED");
    });
    expect(screen.queryByText("This folder is empty")).not.toBeInTheDocument();
  });

  it("walks MigrationWizardView through preview and start with mocked Tauri commands", async () => {
    const mockedInvoke = vi.mocked(invoke);
    mockedInvoke.mockImplementation(async (cmd) => {
      if (cmd === "plan_migration") {
        return {
          totalFiles: 3,
          totalBytes: 2048,
          existingDestinationCount: 1,
          conflictPolicy: "skip",
          items: [
            {
              name: "report.pdf",
              relativePath: "/report.pdf",
              sizeBytes: 2048,
              existsAtDestination: false,
            },
          ],
          warnings: [],
          relayNotice: "Transfers relay through your local machine.",
        };
      }
      if (cmd === "start_migration") {
        return {
          id: "tx-new-1",
          sourceAccountId: "acc-gd",
          destinationAccountId: "acc-od",
          sourcePath: "/",
          destinationPath: "/Backups",
          conflictPolicy: "skip",
          status: "queued",
          totalFiles: 3,
          completedFiles: 0,
          failedFiles: 0,
          totalBytes: 2048,
          transferredBytes: 0,
          errorMessage: null,
          createdAt: "2026-12-04T00:00:00Z",
          updatedAt: "2026-12-04T00:00:00Z",
          completedAt: null,
        };
      }
      return undefined;
    });

    const onMigrationStarted = vi.fn(async () => undefined);
    render(
      <MigrationWizardView
        accounts={[
          {
            id: "acc-gd",
            provider: "gdrive",
            displayName: "Drive Account",
            accountIdentifier: "drive@example.com",
            status: "connected",
            credentialRef: "acct_gdrive_1",
            lastValidatedAt: null,
            createdAt: "2026-12-04T00:00:00Z",
            updatedAt: "2026-12-04T00:00:00Z",
          },
          {
            id: "acc-od",
            provider: "onedrive",
            displayName: "OneDrive Account",
            accountIdentifier: "od@example.com",
            status: "connected",
            credentialRef: "acct_onedrive_1",
            lastValidatedAt: null,
            createdAt: "2026-12-04T00:00:00Z",
            updatedAt: "2026-12-04T00:00:00Z",
          },
        ]}
        onMigrationStarted={onMigrationStarted}
      />
    );

    // Step 1 -> Step 2 -> Step 3 -> Step 4 -> Step 5 -> Step 6
    for (let i = 0; i < 5; i += 1) {
      fireEvent.click(screen.getByRole("button", { name: /^Next$/i }));
    }

    fireEvent.click(screen.getByRole("button", { name: /Preview Migration/i }));
    await waitFor(() => {
      expect(screen.getByText("Step 7: Review Migration Preview")).toBeInTheDocument();
    });
    expect(screen.getByText("/report.pdf")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /^Next$/i }));
    expect(screen.getByText("Step 8: Ready to Execute")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Confirm & Start Migration/i }));
    await waitFor(() => {
      expect(onMigrationStarted).toHaveBeenCalledTimes(1);
    });
  });
});
