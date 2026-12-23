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
    expect(hint.textContent).toMatch(/go only to the model on this computer/);
    expect(hint.textContent).toMatch(/summaries Sovatela\s+makes of long chats/);
    expect(hint.textContent).toMatch(/search terms go to your search provider/);
    expect(hint.textContent).toMatch(/read by\s+the model if it reads pictures/);
    expect(hint.textContent).toMatch(/never sent to Scaleway instead/);
    expect(hint.textContent).toMatch(/Usage doesn't\s+count local chat/);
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
        builtin_model: "",
        local_pictures: false,
        pictures_here: false,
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

describe("finding an engine on this computer", () => {
  const openLocal = async () => {
    responses.get_chat_settings = async () => local({ url: "", model: "", key_set: false });
    const view = render(KeyPage, { props: { mode: "settings" } });
    await screen.findByTestId("find-engines");
    return view;
  };

  it("lists what answered and fills in the address and its models", async () => {
    responses.find_chat_engines = async () => [
      { name: "LM Studio", url: "http://127.0.0.1:1234/v1", needs_key: false, models: ["a", "b"] },
      { name: "Ollama", url: "http://127.0.0.1:11434/v1", needs_key: true, models: [] },
    ];
    const { container } = await openLocal();
    await fireEvent.click(screen.getByTestId("find-engines"));
    const list = await screen.findByTestId("found-engines");
    expect(list.textContent).toMatch(/LM Studio at http:\/\/127\.0\.0\.1:1234\/v1 — 2\s+models/);
    expect(list.textContent).toMatch(/Ollama .* wants a key/);
    await fireEvent.click(screen.getAllByRole("button", { name: "Use this" })[0]);
    const url = container.querySelector('input[placeholder="http://127.0.0.1:1235/v1"]');
    expect(url.value).toBe("http://127.0.0.1:1234/v1");
    const select = screen.getByTestId("chat-model-select");
    expect([...select.options].map((o) => o.value)).toEqual(["a", "b"]);
    expect(select.value).toBe("a");
    invoke.mockClear();
    await fireEvent.click(screen.getByRole("button", { name: /Save chat settings|Saved ✓/ }));
    expect(invoke).toHaveBeenCalledWith(
      "set_chat_settings",
      expect.objectContaining({
        settings: expect.objectContaining({ url: "http://127.0.0.1:1234/v1", model: "a" }),
      }),
    );
  });

  it("says where it looked when nothing answered", async () => {
    responses.find_chat_engines = async () => [];
    await openLocal();
    await fireEvent.click(screen.getByTestId("find-engines"));
    expect((await screen.findByTestId("no-engines")).textContent).toMatch(/11434/);
  });

  it("asks an engine for its models with the key typed, and shows a refusal", async () => {
    responses.list_chat_models = async () => {
      throw "The engine wants a key before it lists its models.";
    };
    const { container } = await openLocal();
    const url = container.querySelector('input[placeholder="http://127.0.0.1:1235/v1"]');
    await fireEvent.input(url, { target: { value: "http://127.0.0.1:8080/v1" } });
    const key = container.querySelector('input[type="password"][placeholder^="The key the engine"]');
    await fireEvent.input(key, { target: { value: "k" } });
    await fireEvent.click(screen.getByTestId("list-models"));
    expect(invoke).toHaveBeenCalledWith("list_chat_models", {
      url: "http://127.0.0.1:8080/v1",
      key: "k",
    });
    expect((await screen.findByTestId("models-error")).textContent).toMatch(/wants a key/);
  });
});

describe("the model Sovatela runs", () => {
  const engine = (extra = {}) => ({
    supported: true,
    memory_gb: 8,
    recommended: "qwen3-4b",
    selected: "qwen3-4b",
    engine_installed: false,
    engine_version: "b13604",
    models_dir: "/Users/x/Library/Application Support/com.anaubi.sovatela/models",
    models_dir_custom: false,
    running: false,
    downloading: false,
    models: [
      { id: "qwen3-1.7b", label: "Qwen3 1.7B", size: 1107409472, memory_gb: 0, downloaded: false, fits: true },
      { id: "qwen3-4b", label: "Qwen3 4B", size: 2497281312, memory_gb: 8, downloaded: false, fits: true },
      { id: "qwen3-8b", label: "Qwen3 8B", size: 5027784512, memory_gb: 16, downloaded: false, fits: false },
    ],
    ...extra,
  });
  const openBuiltin = async (state) => {
    responses.get_chat_settings = async () => ({
      provider: "builtin",
      url: "",
      model: "",
      builtin_model: "qwen3-4b",
    });
    responses.get_builtin_engine = async () => state;
    render(KeyPage, { props: { mode: "settings" } });
  };

  it("says what it downloads and how the engine is confined, and suggests a model", async () => {
    await openBuiltin(engine());
    const hint = await screen.findByTestId("builtin-hint");
    expect(hint.textContent).toMatch(/checksum built into Sovatela/);
    // jsdom's user agent names no Mac or Windows, so this is the Linux text,
    // which does not promise what Landlock cannot keep.
    expect(hint.textContent).toMatch(/Linux sandbox \(Landlock and a system-call filter\)/);
    expect(hint.textContent).toMatch(/anything it started would be held in the same sandbox/);
    expect(hint.textContent).not.toMatch(/start other programs/);
    expect(hint.textContent).toMatch(/key made fresh each time/);
    expect(screen.getByText(/Qwen3 4B · 2\.5 GB/).textContent).toMatch(/suggested for this computer/);
    await fireEvent.click(screen.getByTestId("builtin-download"));
    expect(invoke).toHaveBeenCalledWith(
      "download_builtin_model",
      expect.objectContaining({ modelId: "qwen3-4b" }),
    );
  });

  it("promises on a Mac that the engine starts no other program", async () => {
    const ua = vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Macintosh)");
    try {
      await openBuiltin(engine());
      const hint = await screen.findByTestId("builtin-hint");
      expect(hint.textContent).toMatch(
        /macOS sandbox: it can't reach the internet, read your files or start other programs/,
      );
    } finally {
      ua.mockRestore();
    }
  });

  it("warns about a model too large for this computer", async () => {
    await openBuiltin(engine({ selected: "qwen3-8b" }));
    await screen.findByTestId("builtin-hint");
    const big = document.querySelector('input[name="builtin-model"][value="qwen3-8b"]');
    await fireEvent.click(big);
    expect((await screen.findByTestId("builtin-too-big")).textContent).toMatch(/16 GB or more/);
    expect(invoke).toHaveBeenCalledWith(
      "set_chat_settings",
      expect.objectContaining({
        settings: expect.objectContaining({ provider: "builtin", builtin_model: "qwen3-8b" }),
      }),
    );
  });

  it("is ready once downloaded, and the model can be stopped or deleted", async () => {
    const ready = engine({ engine_installed: true, running: true });
    ready.models[1].downloaded = true;
    await openBuiltin(ready);
    expect((await screen.findByTestId("builtin-ready")).textContent).toMatch(/running now/);
    await fireEvent.click(screen.getByRole("button", { name: "Stop the model now" }));
    expect(invoke).toHaveBeenCalledWith("stop_builtin_engine", undefined);
    await fireEvent.click(screen.getByRole("button", { name: "Delete this model…" }));
    expect(invoke).toHaveBeenCalledWith("remove_builtin_model", { modelId: "qwen3-4b" });
  });

  it("is not offered as working where it can't run", async () => {
    await openBuiltin(engine({ supported: false }));
    expect((await screen.findByTestId("builtin-unsupported")).textContent).toMatch(
      /Macs with Apple silicon/,
    );
    expect(screen.queryByTestId("builtin-download")).toBeNull();
  });
});

describe("pictures", () => {
  const models = [
    { id: "ministral-3-3b", label: "Ministral 3 3B (Mistral) — reads pictures", size: 2988524864, memory_gb: 8, downloaded: false, fits: true, pictures: true },
    { id: "qwen3-vl-4b", label: "Qwen3-VL 4B (Qwen) — reads pictures most accurately", size: 2951255968, memory_gb: 8, downloaded: false, fits: true, pictures: true },
    { id: "qwen3-4b", label: "Qwen3 4B — text only", size: 2497281312, memory_gb: 8, downloaded: false, fits: true, pictures: false },
  ];
  const engine = (extra = {}) => ({
    supported: true,
    memory_gb: 8,
    recommended: "ministral-3-3b",
    selected: "ministral-3-3b",
    engine_installed: false,
    engine_version: "b13604",
    models_dir: "/x/models",
    models_dir_custom: false,
    running: false,
    downloading: false,
    picture_reader: "",
    picture_offer: "ministral-3-3b",
    models: models.map((m) => ({ ...m })),
    ...extra,
  });
  const open = (chat, state) => {
    responses.get_chat_settings = async () => ({ url: "", model: "", ...chat });
    responses.get_builtin_engine = async () => state;
    return render(KeyPage, { props: { mode: "settings" } });
  };

  it("with GLM, are sent to Mistral on Scaleway until reading here is switched on", async () => {
    open({ provider: "scaleway", pictures_here: false }, engine());
    const box = await screen.findByTestId("pictures-here");
    expect(box.checked).toBe(false);
    const hint = screen.getByTestId("pictures-here-hint").textContent;
    expect(hint).toMatch(/Off: a chat with a picture is answered by Mistral's vision model on\s+Scaleway/);
    expect(hint).toMatch(/the picture itself never leaves this computer/);
    expect(hint).toMatch(/misreads\s+more than Mistral's does/);
    await fireEvent.click(box);
    expect(invoke).toHaveBeenCalledWith(
      "set_chat_settings",
      expect.objectContaining({
        settings: expect.objectContaining({ provider: "scaleway", pictures_here: true }),
      }),
    );
    // Nothing that reads pictures is downloaded: it says so, and offers the default.
    expect((await screen.findByTestId("pictures-here-missing")).textContent).toMatch(
      /a message with a\s+picture is not sent/,
    );
    const offer = screen.getByTestId("pictures-here-download");
    expect(offer.textContent).toMatch(/Download Ministral 3 3B \(Mistral\)\s+\(3\.0 GB\)/);
    await fireEvent.click(offer);
    expect(invoke).toHaveBeenCalledWith(
      "download_builtin_model",
      expect.objectContaining({ modelId: "ministral-3-3b" }),
    );
  });

  it("names the model that reads them once it is downloaded", async () => {
    const state = engine({ engine_installed: true, picture_reader: "qwen3-vl-4b" });
    state.models[1].downloaded = true;
    open({ provider: "scaleway", pictures_here: true }, state);
    expect((await screen.findByTestId("pictures-here-ready")).textContent).toMatch(
      /read by Qwen3-VL 4B \(Qwen\), downloaded ✓,\s+in the same sandbox/,
    );
    expect(screen.queryByTestId("pictures-here-download")).toBeNull();
  });

  it("can't be read here where Sovatela can't run a model", async () => {
    open({ provider: "scaleway", pictures_here: true }, engine({ supported: false }));
    expect((await screen.findByTestId("pictures-here-unsupported")).textContent).toMatch(
      /Macs with Apple silicon/,
    );
    expect(screen.queryByTestId("pictures-here-download")).toBeNull();
  });

  it("with an engine you run, go to it only when it is said to read them", async () => {
    open({ provider: "local", url: "http://127.0.0.1:1234/v1", model: "gemma", local_pictures: false }, engine());
    const box = await screen.findByTestId("local-pictures");
    expect(box.checked).toBe(false);
    // A text-only engine can have them read here instead.
    expect(screen.getByTestId("pictures-here-hint").textContent).toMatch(
      /your model\s+gets what it read as text/,
    );
    await fireEvent.click(box);
    expect(screen.queryByTestId("pictures-here")).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: /Save chat settings|Saved ✓/ }));
    expect(invoke).toHaveBeenCalledWith(
      "set_chat_settings",
      expect.objectContaining({
        settings: expect.objectContaining({ provider: "local", local_pictures: true }),
      }),
    );
  });

  it("with the model Sovatela runs, are read by that model, so reading here isn't offered", async () => {
    open({ provider: "builtin", builtin_model: "ministral-3-3b" }, engine());
    expect((await screen.findByTestId("builtin-hint")).textContent).toMatch(/checksum/);
    expect(screen.getByText(/Ministral 3 3B \(Mistral\) — reads pictures · 3\.0 GB/).textContent)
      .toMatch(/suggested for this computer/);
    expect(screen.queryByTestId("pictures-here")).toBeNull();
  });
});

describe("asking before the web", () => {
  it("is off until switched on, and saves at once", async () => {
    responses.get_chat_settings = async () => ({ provider: "scaleway", url: "", model: "" });
    responses.get_ask_before_web = async () => false;
    render(KeyPage, { props: { mode: "settings" } });
    const box = await screen.findByTestId("ask-before-web");
    expect(box.checked).toBe(false);
    await fireEvent.click(box);
    expect(invoke).toHaveBeenCalledWith("set_ask_before_web", { on: true });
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
