import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App";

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
});
