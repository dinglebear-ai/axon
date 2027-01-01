import { expect, test, vi } from "vitest";

const initialize = vi.hoisted(() => vi.fn());
vi.mock("mermaid", () => ({
  default: { initialize, render: vi.fn() },
}));

import { mermaidPlugin } from "./mermaidPlugin";

test("diagram configuration cannot override the renderer safety defaults", () => {
  mermaidPlugin.getMermaid({ theme: "default" });
  expect(initialize).toHaveBeenCalledWith(
    expect.objectContaining({
      securityLevel: "strict",
      theme: "dark",
      flowchart: { htmlLabels: false, curve: "basis" },
    }),
  );
});
