import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, within } from "@testing-library/svelte";

// Settings → Sync with your iPhone. Hidden until the backend's `sync_status`
// says sync is available, which it doesn't until the engine is in the build
// (src-tauri/src/sync/mod.rs). What the section says and which command each
// button calls are checked here; the commands themselves come with the engine,
// and their confirmations are native dialogs in Rust.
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
import KeyPage from "../src/lib/KeyPage.svelte";
import SyncSection, { CODE_SECONDS } from "../src/lib/SyncSection.svelte";

const MAC = "7d1f2c4a-0b5e-4c8e-9a1d-3f6b2e8c9d01";
const PHONE = "c2a9e6b4-5d3f-4a7c-8e1b-9f0d2c6a4b17";
// A 1×1 PNG: what the backend hands over is an image, never the key as text.
const IMAGE =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

const off = { available: true, on: false, folder: null, devices: [], problem: null };
const on = {
  available: true,
  on: true,
  folder: "Sovatela Sync",
  problem: null,
  devices: [
    { id: MAC, name: "Studio Mac", kind: "mac", last_seen_ms: 1763452800000, this_device: true },
    { id: PHONE, name: "Anna's iPhone", kind: "iphone", last_seen_ms: 1763452800000, this_device: false },
  ],
};

let answers;
beforeEach(() => {
  answers = {};
  invoke.mockReset();
  invoke.mockImplementation((cmd) => {
    if (cmd in answers) {
      const a = answers[cmd];
      return a instanceof Error ? Promise.reject(a) : Promise.resolve(a);
    }
    return Promise.resolve(null);
  });
});
afterEach(() => vi.useRealTimers());

const calls = (cmd) => invoke.mock.calls.filter(([c]) => c === cmd);
const settle = () => new Promise((r) => setTimeout(r, 0));

describe("where the section appears", () => {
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

  async function settings(status) {
    Object.assign(answers, canned, { sync_status: status });
    render(KeyPage, { props: { mode: "settings" } });
    await settle();
  }

  it("is hidden while the backend says sync isn't available", async () => {
    await settings({ ...off, available: false });
    expect(calls("sync_status")).toHaveLength(1);
    expect(screen.queryByText("Sync with your iPhone")).toBeNull();
  });

  it("is hidden when the backend gives no answer", async () => {
    await settings(null);
    expect(screen.queryByText("Sync with your iPhone")).toBeNull();
  });

  it("shows under History & privacy once it is available", async () => {
    await settings(off);
    expect(screen.getByText("Sync with your iPhone")).toBeTruthy();
  });

  it("says Delete all data also stops sync, only while sync is on", async () => {
    await settings(on);
    expect(screen.getByText(/this also stops syncing on this Mac/)).toBeTruthy();
  });

  it("says nothing about sync beside Delete all data while it is off", async () => {
    await settings(off);
    expect(screen.queryByText(/this also stops syncing on this Mac/)).toBeNull();
  });
});

describe("sync off", () => {
  it("says what syncs and what never does, then turns on through the backend", async () => {
    const onChanged = vi.fn();
    render(SyncSection, { props: { status: off, recording: true, onChanged } });
    const syncs = screen.getByText("What syncs").nextElementSibling;
    const never = screen.getByText("What never syncs").nextElementSibling;
    expect(within(never).getByText(/Any API key/)).toBeTruthy();
    expect(syncs.textContent).not.toMatch(/key/i);
    expect(screen.getByText(/shape of your history, not what is in it/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Turn on sync…" }));
    await settle();
    expect(calls("sync_turn_on")).toHaveLength(1);
    expect(onChanged).toHaveBeenCalledOnce();
  });

  it("shows a problem the backend reports", () => {
    render(SyncSection, { props: { status: { ...off, problem: "This folder belongs to another sync group." }, recording: true } });
    expect(screen.getByRole("alert").textContent).toContain("another sync group");
  });
});

describe("sync on", () => {
  it("lists the devices, with Remove only for the others", () => {
    render(SyncSection, { props: { status: on, recording: true } });
    expect(screen.getByText("Sovatela Sync")).toBeTruthy();
    expect(screen.getByText(/This Mac/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Remove Studio Mac from sync" })).toBeNull();
    expect(screen.getByRole("button", { name: "Remove Anna's iPhone from sync" })).toBeTruthy();
  });

  it("says which device needs to pair again after a new key", () => {
    const IPAD = "0e4b7c2d-9a1f-4e6b-8c3d-5f2a1b9e7d04";
    const status = {
      ...on,
      devices: [
        ...on.devices,
        { id: IPAD, name: "iPad", kind: "iphone", last_seen_ms: 1, this_device: false, needs_pairing: true },
      ],
    };
    render(SyncSection, { props: { status, recording: true } });
    expect(screen.getByText(/Needs to pair again/)).toBeTruthy();
    expect(screen.getAllByText(/Needs to pair again/)).toHaveLength(1);
    expect(screen.getByRole("button", { name: "Remove iPad from sync" })).toBeTruthy();
  });

  it("removes a device by its id, and refreshes", async () => {
    const onChanged = vi.fn();
    render(SyncSection, { props: { status: on, recording: true, onChanged } });
    await fireEvent.click(screen.getByRole("button", { name: "Remove Anna's iPhone from sync" }));
    await settle();
    expect(calls("sync_remove_device")).toEqual([["sync_remove_device", { device: PHONE }]]);
    expect(onChanged).toHaveBeenCalledOnce();
  });

  it("stops through the backend, which asks first", async () => {
    render(SyncSection, { props: { status: on, recording: true } });
    expect(screen.getByText(/Your other devices keep their copies/)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Stop syncing…" }));
    await settle();
    expect(calls("sync_stop")).toHaveLength(1);
  });

  it("says nothing when the person declines the dialog", async () => {
    answers.sync_stop = new Error("cancelled");
    render(SyncSection, { props: { status: on, recording: true } });
    await fireEvent.click(screen.getByRole("button", { name: "Stop syncing…" }));
    await settle();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows what went wrong otherwise", async () => {
    answers.sync_stop = new Error("The sync folder could not be reached.");
    render(SyncSection, { props: { status: on, recording: true } });
    await fireEvent.click(screen.getByRole("button", { name: "Stop syncing…" }));
    await settle();
    expect(screen.getByRole("alert").textContent).toContain("could not be reached");
  });

  it("says recording off writes nothing to the folder either", () => {
    render(SyncSection, { props: { status: on, recording: false } });
    expect(screen.getByText(/Recording is off, so nothing new is written/)).toBeTruthy();
  });
});

describe("the pairing code", () => {
  async function showCode() {
    answers.sync_show_code = { image: IMAGE };
    render(SyncSection, { props: { status: on, recording: true } });
    await fireEvent.click(screen.getByRole("button", { name: "Add an iPhone…" }));
    await settle();
  }

  it("is shown as an image, with what it is said beside it", async () => {
    await showCode();
    const img = screen.getByAltText("Pairing code for your iPhone");
    expect(img.getAttribute("src")).toBe(IMAGE);
    expect(screen.getByText(/This code is the sync key/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Add an iPhone…" })).toBeNull();
  });

  it("hides when the window loses focus, and tells the backend", async () => {
    await showCode();
    await fireEvent.blur(window);
    expect(screen.queryByAltText("Pairing code for your iPhone")).toBeNull();
    expect(calls("sync_hide_code")).toHaveLength(1);
  });

  it("hides on its own after a minute", async () => {
    vi.useFakeTimers();
    answers.sync_show_code = { image: IMAGE };
    render(SyncSection, { props: { status: on, recording: true } });
    await fireEvent.click(screen.getByRole("button", { name: "Add an iPhone…" }));
    await vi.advanceTimersByTimeAsync(0);
    expect(screen.getByAltText("Pairing code for your iPhone")).toBeTruthy();
    await vi.advanceTimersByTimeAsync((CODE_SECONDS - 1) * 1000);
    expect(screen.getByAltText("Pairing code for your iPhone")).toBeTruthy();
    await vi.advanceTimersByTimeAsync(1000);
    expect(screen.queryByAltText("Pairing code for your iPhone")).toBeNull();
    expect(calls("sync_hide_code")).toHaveLength(1);
  });

  it("hides when asked", async () => {
    await showCode();
    await fireEvent.click(screen.getByRole("button", { name: "Hide the code" }));
    expect(screen.queryByAltText("Pairing code for your iPhone")).toBeNull();
    expect(calls("sync_hide_code")).toHaveLength(1);
  });

  it("refuses anything but an image", async () => {
    answers.sync_show_code = { image: "sovatela-sync:1:4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a20:AAAA" };
    render(SyncSection, { props: { status: on, recording: true } });
    await fireEvent.click(screen.getByRole("button", { name: "Add an iPhone…" }));
    await settle();
    expect(screen.queryByRole("img")).toBeNull();
    expect(screen.getByRole("alert").textContent).toContain("could not be shown");
  });
});
