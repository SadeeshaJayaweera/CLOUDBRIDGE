import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App dashboard and navigation", () => {
  it("renders dashboard metrics and empty states without fake data", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: "Dashboard" })).toBeInTheDocument();
    expect(screen.getByText("Connected Accounts")).toBeInTheDocument();
    expect(screen.getByText("Total Bytes Transferred")).toBeInTheDocument();
    expect(screen.getByText("No cloud accounts connected")).toBeInTheDocument();
    expect(screen.getByText("No active sync profiles")).toBeInTheDocument();
  });

  it("navigates to Security & Privacy and About CloudBridge", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: /Security & Privacy/i }));
    expect(screen.getByText("OS-Backed Credential Storage")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /About CloudBridge/i }));
    expect(screen.getByText("MIT License")).toBeInTheDocument();
  });
});
