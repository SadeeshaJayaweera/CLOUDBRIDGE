import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import { ConnectedAccountsView } from "./features/accounts/ConnectedAccountsView";
import { ConflictsView } from "./features/sync/ConflictsView";
import { SyncManagerView } from "./features/sync/SyncManagerView";
import { ActiveTransfersView } from "./features/transfers/ActiveTransfersView";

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
});
