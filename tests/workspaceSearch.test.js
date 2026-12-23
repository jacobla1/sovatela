import { describe, it, expect, vi } from "vitest";
import { render, screen } from "@testing-library/svelte";

// Workspace search (src-tauri/src/workspace_search.rs) is tested in Rust; this
// checks that Settings says what it does and what it closes.

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd) => {
    if (cmd === "list_conversations") return [];
    if (cmd === "list_projects") return [];
    if (cmd === "list_memories") return [];
    if (cmd === "get_memory_settings")
      return { about_you: "", custom_instructions: "", auto_memory: false };
    return null;
  }),
  Channel: class {
    set onmessage(_fn) {}
  },
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
  ask: vi.fn().mockResolvedValue(false),
}));

import KeyPage from "../src/lib/KeyPage.svelte";

describe("Settings → Workspace folder", () => {
  it("says the folder can be searched, how, and that the web closes after", async () => {
    render(KeyPage, { props: { mode: "settings" } });
    const hint = await screen.findByTestId("workspace-search-hint");
    expect(hint.textContent).toMatch(/search the text of every file/);
    expect(hint.textContent).toMatch(/PDFs and Office documents/);
    // jsdom's user agent names no Mac or Windows: the Linux text.
    expect(hint.textContent).toMatch(/system's own\s+index \(Baloo or Tracker, if one is installed\)/);
    expect(hint.textContent).toMatch(/Sovatela keeps no index\s+of its own/);
    expect(hint.textContent).toMatch(/stays on this computer/);
    expect(hint.textContent).toMatch(/can't use the web\s+for the rest of that reply/);
  });

  it.each([
    ["Mozilla/5.0 (Macintosh)", "Spotlight"],
    ["Mozilla/5.0 (Windows NT 10.0)", "Windows Search"],
  ])("names the index this system has (%s)", async (agent, index) => {
    const ua = vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
    try {
      render(KeyPage, { props: { mode: "settings" } });
      const hint = await screen.findByTestId("workspace-search-hint");
      expect(hint.textContent).toMatch(new RegExp(`system's own\\s+index \\(${index}\\)`));
    } finally {
      ua.mockRestore();
    }
  });
});
