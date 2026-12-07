import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/svelte";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

// Sync that has stopped says so above the chat, not only in Settings → Sync.
//
// On 2026-11-21 a rebuilt Mac app waited for Keychain consent and every sync
// round failed for an hour. The reason was in Settings → Sync and nowhere
// else, so the only symptom was a chat from the iPad that never arrived.

const repo = resolve(import.meta.dirname, "..");
const read = (p) => readFileSync(join(repo, p), "utf8");

const responses = {};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd, args) => {
    if (responses[cmd]) return responses[cmd](args);
    if (cmd === "list_conversations") return [];
    if (cmd === "list_projects") return [];
    if (cmd === "list_memories") return [];
    if (cmd === "check_connection") return "ok";
    if (cmd === "get_memory_settings")
      return { about_you: "", custom_instructions: "", auto_memory: false };
    return null;
  }),
  Channel: class {
    set onmessage(_fn) {}
  },
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ ask: vi.fn().mockResolvedValue(true) }));

import Chat from "../src/lib/Chat.svelte";

const PROBLEM = "The sync key could not be read from the Keychain.";
const bar = () => document.querySelector(".sync-problem-bar");

beforeEach(() => {
  vi.clearAllMocks();
  for (const k of Object.keys(responses)) delete responses[k];
});

describe("a sync problem is shown above the chat", () => {
  it("names the problem and leads to Settings → Sync", async () => {
    responses.sync_status = async () => ({ available: true, on: true, devices: [], problem: PROBLEM });
    const onOpenSettings = vi.fn();
    render(Chat, { props: { onOpenSettings } });
    const el = await waitFor(() => {
      expect(bar()).toBeTruthy();
      return bar();
    });
    expect(el.getAttribute("role")).toBe("alert");
    expect(el.textContent).toContain("Sync isn't working.");
    expect(el.textContent).toContain(PROBLEM);
    await fireEvent.click(screen.getByRole("button", { name: "Sync settings" }));
    expect(onOpenSettings).toHaveBeenCalledWith("sync");
  });

  it("can be dismissed", async () => {
    responses.sync_status = async () => ({ available: true, on: true, devices: [], problem: PROBLEM });
    render(Chat, { props: { onOpenSettings: vi.fn() } });
    await waitFor(() => expect(bar()).toBeTruthy());
    const dismiss = bar().querySelectorAll("button")[1];
    await fireEvent.click(dismiss);
    expect(bar()).toBeNull();
  });

  it("is not shown when sync is off or fine", async () => {
    responses.sync_status = async () => ({ available: true, on: false, devices: [], problem: PROBLEM });
    render(Chat, { props: { onOpenSettings: vi.fn() } });
    await new Promise((r) => setTimeout(r, 20));
    expect(bar()).toBeNull();
  });

  it("is kept current by the backend after every round that changes it", () => {
    // The event the window listens for is the one the round emits.
    expect(read("src/lib/Chat.svelte")).toContain('listen("sync-problem"');
    const app = read("src-tauri/src/sync/app.rs");
    expect(app).toContain('app.emit("sync-problem", after)');
    // And Settings opens the Sync section when sent there.
    expect(read("src/lib/KeyPage.svelte")).toContain('open={scrollTo === "sync"}');
  });
});
