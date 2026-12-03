import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  it("renders CloudBridge title and tagline", () => {
    render(<App />);
    expect(screen.getByText("CloudBridge")).toBeInTheDocument();
    expect(screen.getByText("Move your cloud. Your way.")).toBeInTheDocument();
  });
});
