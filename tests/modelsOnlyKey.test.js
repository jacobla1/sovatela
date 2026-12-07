import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/svelte";

// The key page's "make a key for the AI models only" flow. The sequence
// itself (look-up, dialogs, making, undo, deletion) is Rust's, tested against
// a fake Scaleway in src-tauri/src/iam.rs; this checks what the page sends
// and how it reports each outcome.
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class {},
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
  ask: vi.fn().mockResolvedValue(false),
}));

import { invoke } from "@tauri-apps/api/core";
import KeyPage, { oldKeyNote } from "../src/lib/KeyPage.svelte";

const SECRET = "11111111-2222-4333-8444-555555555555";
const AK = "SCWABCDEFGHJK1234567";

let outcome;
const canned = {
  get_key_hint: "abcd",
  get_search_settings: { provider: "linkup", linkup_key_set: false },
  get_image_settings: { provider: "ovh", ovh_key_set: false, bfl_key_set: false },
  get_history_settings: { save_history: true, dir: "" },
  get_workspace_dir: "",
  get_memory_settings: { about_you: "", custom_instructions: "", auto_memory: false },
  list_memories: [],
  get_terminal_key_status: [false, null],
};

beforeEach(() => {
  outcome = { outcome: "made", terminal: false, old_key: "deleted" };
  invoke.mockReset();
  invoke.mockImplementation((cmd) => {
    if (cmd === "make_models_only_key") return Promise.resolve(outcome);
    return Promise.resolve(cmd in canned ? canned[cmd] : null);
  });
});

async function fillAndMake({ terminal = false } = {}) {
  const onSaved = vi.fn();
  render(KeyPage, { props: { mode: "settings", onSaved } });
  await new Promise((r) => setTimeout(r, 0));
  await fireEvent.input(screen.getByPlaceholderText(/11111111-2222-3333/), { target: { value: ` ${SECRET} ` } });
  const button = screen.getByRole("button", { name: "Make a models-only key" });
  expect(button.disabled).toBe(true);
  await fireEvent.input(screen.getByPlaceholderText("SCWXXXXXXXXXXXXXXXXX"), { target: { value: AK } });
  if (terminal) await fireEvent.click(screen.getByLabelText(/separate key for the terminal/));
  expect(button.disabled).toBe(false);
  await fireEvent.click(button);
  await new Promise((r) => setTimeout(r, 0));
  return onSaved;
}

describe("making a models-only key from the key page", () => {
  it("sends the key, its Access Key ID and the terminal choice once, and stays on the page", async () => {
    const onSaved = await fillAndMake({ terminal: true });
    const calls = invoke.mock.calls.filter(([c]) => c === "make_models_only_key");
    expect(calls).toEqual([["make_models_only_key", { key: SECRET, accessKey: AK, terminal: true }]]);
    // No other command saw the pasted key.
    for (const [cmd, args] of invoke.mock.calls) {
      if (cmd !== "make_models_only_key") expect(JSON.stringify(args ?? {})).not.toContain(SECRET);
    }
    expect(screen.getByText(/now uses a key that can only call the AI models/)).toBeTruthy();
    expect(screen.getByText(/was deleted, and Scaleway no longer accepts it/)).toBeTruthy();
    expect(screen.getByPlaceholderText(/11111111-2222-3333/).value).toBe("");
    expect(onSaved).not.toHaveBeenCalled();
  });

  it("names what could not be deleted after a failure", async () => {
    outcome = {
      outcome: "failed",
      message: "Making the policy failed: Scaleway answered 500: quota reached",
      leftovers: [{ kind: "application", id: "33333333-4444-4555-8666-777777777777", console: "https://console.scaleway.com/iam/applications" }],
    };
    await fillAndMake();
    expect(screen.getByRole("alert").textContent).toContain("quota reached");
    expect(screen.getByText("33333333-4444-4555-8666-777777777777")).toBeTruthy();
    // The pasted key stays in the field, to save as it is or try again.
    expect(screen.getByPlaceholderText(/11111111-2222-3333/).value).toBe(` ${SECRET} `);
  });

  it("says nothing when the person cancelled", async () => {
    outcome = { outcome: "cancelled" };
    await fillAndMake();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByText(/now uses a key/)).toBeNull();
  });

  it("puts each fate of the pasted key in words", () => {
    expect(oldKeyNote("deleted")).toMatch(/no longer accepts it/);
    expect(oldKeyNote("kept")).toMatch(/still in your Scaleway account/);
    expect(oldKeyNote("still_works")).toMatch(/belonged to another key/);
    expect(oldKeyNote("unproven")).toMatch(/couldn't yet confirm/);
    expect(oldKeyNote({ not_deleted: { message: "permission denied" } })).toMatch(/didn't delete .*\(permission denied\)/);
  });
});
