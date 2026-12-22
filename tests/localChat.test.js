import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/svelte";

// Chat on this computer (Settings → Chat model). The backend decides where a
// reply goes and is tested in lib.rs; these check that the interface offers
// the choice, says what stays on this computer and what doesn't, and labels
// replies by where they come from.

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
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
  ask: vi.fn().mockResolvedValue(false),
}));

import { invoke } from "@tauri-apps/api/core";
import KeyPage from "../src/lib/KeyPage.svelte";
import Chat from "../src/lib/Chat.svelte";

beforeEach(() => {
  vi.clearAllMocks();
  for (const k of Object.keys(responses)) delete responses[k];
});

const local = (extra = {}) => ({
  provider: "local",
  url: "http://127.0.0.1:1235/v1",
  model: "qwen3-4b",
  key_set: true,
  ...extra,
});

describe("Settings → Chat model", () => {
  it("offers GLM on Scaleway by default, with no local fields", async () => {
    responses.get_chat_settings = async () => ({ provider: "scaleway", url: "", model: "" });
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    const scaleway = await waitFor(() => {
      const r = container.querySelector('input[name="chat-provider"][value="scaleway"]');
      expect(r.checked).toBe(true);
      return r;
    });
    expect(scaleway).toBeTruthy();
    expect(screen.queryByTestId("local-chat-hint")).toBeNull();
    expect(container.querySelector('input[placeholder="http://127.0.0.1:1235/v1"]')).toBeNull();
  });

  it("says what stays on this computer and what doesn't", async () => {
    responses.get_chat_settings = async () => local();
    render(KeyPage, { props: { mode: "settings" } });
    const hint = await screen.findByTestId("local-chat-hint");
    expect(hint.textContent).toMatch(/go only to this address/);
    expect(hint.textContent).toMatch(/summaries Sovatela\s+makes of long chats/);
    expect(hint.textContent).toMatch(/search terms go to your search provider/);
    expect(hint.textContent).toMatch(/aren't sent to\s+Scaleway instead/);
    expect(hint.textContent).toMatch(/Usage doesn't count local chat/);
  });

  it("saves the choice at once, and the key only when one is typed", async () => {
    responses.get_chat_settings = async () => ({ provider: "scaleway", url: "", model: "" });
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    const radio = await waitFor(() => {
      const r = container.querySelector('input[name="chat-provider"][value="local"]');
      expect(r).toBeTruthy();
      return r;
    });
    await fireEvent.click(radio);
    expect(invoke).toHaveBeenCalledWith(
      "set_chat_settings",
      expect.objectContaining({ settings: expect.objectContaining({ provider: "local", key: "" }) }),
    );

    const url = container.querySelector('input[placeholder="http://127.0.0.1:1235/v1"]');
    const model = container.querySelector('input[placeholder="e.g. qwen3-4b"]');
    const key = container.querySelector('input[type="password"][placeholder^="The key the engine"]');
    await fireEvent.input(url, { target: { value: " http://127.0.0.1:1235/v1 " } });
    await fireEvent.input(model, { target: { value: "qwen3-4b" } });
    await fireEvent.input(key, { target: { value: "secret" } });
    invoke.mockClear();
    // The radio's save left the button saying "Saved ✓" for a moment.
    await fireEvent.click(screen.getByRole("button", { name: /Save chat settings|Saved ✓/ }));
    expect(invoke).toHaveBeenCalledWith("set_chat_settings", {
      settings: {
        provider: "local",
        url: "http://127.0.0.1:1235/v1",
        model: "qwen3-4b",
        key: "secret",
      },
    });
    // After a save the engine is asked, and the answer is shown.
    expect((await screen.findByTestId("local-chat-status")).textContent).toMatch(
      /Connected to the model on this computer/,
    );
    // The key field empties: keys are write-only.
    expect(key.value).toBe("");
  });

  it("warns at once about an address elsewhere", async () => {
    responses.get_chat_settings = async () => local({ url: "" });
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    const url = await waitFor(() => {
      const u = container.querySelector('input[placeholder="http://127.0.0.1:1235/v1"]');
      expect(u).toBeTruthy();
      return u;
    });
    await fireEvent.input(url, { target: { value: "https://api.example.eu/v1" } });
    expect((await screen.findByTestId("local-chat-elsewhere")).textContent).toMatch(
      /isn't on this computer/,
    );
    await fireEvent.input(url, { target: { value: "http://localhost:1235/v1" } });
    expect(screen.queryByTestId("local-chat-elsewhere")).toBeNull();
  });

  it("shows the backend's refusal when a save fails", async () => {
    responses.get_chat_settings = async () => local();
    responses.set_chat_settings = async () => {
      throw "http://192.168.1.20:1235/v1 is not on this computer.";
    };
    render(KeyPage, { props: { mode: "settings" } });
    await screen.findByTestId("local-chat-hint");
    await fireEvent.click(screen.getByText("Save chat settings"));
    expect((await screen.findByRole("alert")).textContent).toMatch(
      /Chat settings were not saved: .*not on this computer/,
    );
  });
});

describe("the chat view, with chat on this computer", () => {
  it("names the model and this computer, not GLM and Scaleway", async () => {
    responses.get_chat_target = async () => ({
      local: true,
      ready: true,
      model: "qwen3-4b",
      problem: "",
    });
    const { container } = render(Chat, { props: {} });
    await waitFor(() =>
      expect(container.querySelector(".title-label").textContent).toBe(
        "qwen3-4b · this computer",
      ),
    );
    expect(screen.getByText("Ask qwen3-4b anything")).toBeTruthy();
    // No Scaleway key banner for someone who chose not to use Scaleway.
    expect(container.textContent).not.toMatch(/exploring without a Scaleway key/);
  });

  it("says what is missing, instead of asking for a Scaleway key", async () => {
    responses.get_chat_target = async () => ({
      local: true,
      ready: false,
      model: "",
      problem: "Chat is set to a model on this computer, but no address is set.",
    });
    responses.check_connection = async () => "setup";
    const { container } = render(Chat, { props: {} });
    const banner = await screen.findByTestId("local-chat-banner");
    expect(banner.textContent).toMatch(/no address is set/);
    expect(container.textContent).not.toMatch(/exploring without a Scaleway key/);
  });

  it("keeps GLM on Scaleway as it was", async () => {
    responses.get_chat_target = async () => ({
      local: false,
      ready: true,
      model: "glm-5.3",
      problem: "",
    });
    const { container } = render(Chat, { props: {} });
    await waitFor(() =>
      expect(container.querySelector(".title-label").textContent).toMatch(/· Scaleway$/),
    );
    expect(container.querySelector(".title-label").textContent).not.toMatch(/this computer/);
  });
});
