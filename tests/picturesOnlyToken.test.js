import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/svelte";

// The key page's "make a pictures-only IONOS token" flow. The sequence itself
// (check, dialogs, group, user, token, undo, deletion) is Rust's, tested
// against a fake IONOS in src-tauri/src/ionos_iam.rs; this checks what the
// page sends and how it reports each outcome.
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
import KeyPage, { oldTokenNote } from "../src/lib/KeyPage.svelte";

const TOKEN = "eyJraWQiOiJ4In0.owner.signature";
const EMAIL = "owner+sovatela@example.com";

let outcome;
const canned = {
  get_key_hint: "abcd",
  get_search_settings: { provider: "linkup", linkup_key_set: false },
  get_image_settings: { provider: "ionos", ionos_key_set: false },
  get_history_settings: { save_history: true, dir: "" },
  get_workspace_dir: "",
  get_memory_settings: { about_you: "", custom_instructions: "", auto_memory: false },
  list_memories: [],
  get_terminal_key_status: [false, null],
};

beforeEach(() => {
  outcome = { outcome: "made", old_token: "deleted", expires_on: "2027-12-07" };
  invoke.mockReset();
  invoke.mockImplementation((cmd) => {
    if (cmd === "make_pictures_only_token") return Promise.resolve(outcome);
    return Promise.resolve(cmd in canned ? canned[cmd] : null);
  });
});

async function fillAndMake() {
  render(KeyPage, { props: { mode: "settings" } });
  await screen.findByText(/Connected/);
  const button = screen.getByRole("button", { name: "Make a pictures-only token" });
  expect(button.disabled).toBe(true);
  expect(screen.getByText(/Paste the token you generated in step 3/)).toBeTruthy();
  await fireEvent.input(screen.getByLabelText("IONOS token"), { target: { value: ` ${TOKEN} ` } });
  expect(button.disabled).toBe(true);
  await fireEvent.input(screen.getByLabelText("An email address for the new IONOS user"), {
    target: { value: ` ${EMAIL} ` },
  });
  expect(button.disabled).toBe(false);
  await fireEvent.click(button);
  await new Promise((r) => setTimeout(r, 0));
}

describe("making a pictures-only IONOS token from the key page", () => {
  it("sends the pasted token and the address once, and clears the token", async () => {
    await fillAndMake();
    const calls = invoke.mock.calls.filter(([c]) => c === "make_pictures_only_token");
    expect(calls).toEqual([["make_pictures_only_token", { token: TOKEN, email: EMAIL }]]);
    for (const [cmd, args] of invoke.mock.calls) {
      if (cmd !== "make_pictures_only_token") expect(JSON.stringify(args ?? {})).not.toContain(TOKEN);
    }
    expect(screen.getByText(/now uses a token that can only use the AI Model Hub/).textContent).toContain(
      "2027-12-07",
    );
    expect(screen.getByText(/was deleted, and IONOS no longer accepts it/)).toBeTruthy();
    expect(screen.getByLabelText("IONOS token").value).toBe("");
  });

  it("names what could not be deleted after a failure, and keeps the pasted token", async () => {
    outcome = {
      outcome: "failed",
      message: "Making the user failed: IONOS answered 422: Email address already in use",
      leftovers: [{ kind: "group", id: "11111111-2222-4333-8444-555555555555", console: "https://dcd.ionos.com/" }],
    };
    await fillAndMake();
    expect(screen.getByRole("alert").textContent).toContain("already in use");
    expect(screen.getByText("11111111-2222-4333-8444-555555555555")).toBeTruthy();
    expect(screen.getByLabelText("IONOS token").value).toBe(` ${TOKEN} `);
  });

  it("says nothing changed when the person cancelled", async () => {
    outcome = { outcome: "cancelled" };
    await fillAndMake();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByText("Nothing was changed.")).toBeTruthy();
  });

  it("puts each fate of the pasted token in words", () => {
    expect(oldTokenNote("deleted")).toMatch(/no longer accepts it/);
    expect(oldTokenNote("kept")).toMatch(/Token Manager/);
    expect(oldTokenNote("still_works")).toMatch(/still works/);
    expect(oldTokenNote("unproven")).toMatch(/couldn't yet confirm/);
    expect(oldTokenNote("no_id")).toMatch(/couldn't tell which token/);
    expect(oldTokenNote({ not_deleted: { message: "IONOS answered 403" } })).toMatch(/\(IONOS answered 403\)/);
  });
});
