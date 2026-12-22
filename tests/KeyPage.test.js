import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/svelte";

// Mock the Tauri surface the component imports.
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
import { ask } from "@tauri-apps/plugin-dialog";
import KeyPage from "../src/lib/KeyPage.svelte";

// Canned backend responses. get_usage_summary is rich so the usage panel and
// its per-provider breakdown render for real.
const monthUsage = {
  ai: { input_tokens: 1000, output_tokens: 3000, images: 0, searches: 0, cost: 0.0345 },
  image: { input_tokens: 0, output_tokens: 0, images: 3, searches: 0, cost: 0.044 },
  search: { input_tokens: 0, output_tokens: 0, images: 0, searches: 5, cost: 0.023 },
  image_by_provider: { ovh: { count: 2, cost: 0.008 }, bfl: { count: 1, cost: 0.036 } },
  search_by_provider: { linkup: { count: 5, cost: 0.023 } },
};
const canned = {
  get_key_hint: "abcd",
  get_search_settings: { provider: "linkup", linkup_key_set: true },
  get_image_settings: { provider: "ovh", ovh_key_set: true, bfl_key_set: false },
  get_history_settings: { save_history: true, dir: "" },
  get_workspace_dir: "",
  get_memory_settings: { about_you: "", custom_instructions: "", auto_memory: true },
  list_memories: [],
  get_usage_summary: {
    month: "2026-07",
    this_month: monthUsage,
    all_time: monthUsage,
    pricing: {
      version: "2026-07-24",
      collected: "2026-07-24",
      currency: "EUR",
      converts_currency: true,
      sources: { scaleway: "", bfl: "", ovh: "", linkup: "", staan: "" },
      free: { scaleway: "1M", ovh: "rough estimate", linkup: "x", staan: "x", searxng: "x" },
    },
  },
};

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((cmd) => Promise.resolve(cmd in canned ? canned[cmd] : null));
});

// The composer links straight to a settings section — "set up web search",
// "switch image provider". That scroll runs in an effect which reads the
// section's bound element, and the elements were plain `let`s: the effect ran
// once before they bound, read undefined, and never ran again. Whether the
// deep link worked came down to whether the effect happened to run late.
describe("KeyPage deep links scroll to their section", () => {
  const scrolled = [];
  beforeEach(() => {
    scrolled.length = 0;
    Element.prototype.scrollIntoView = function () {
      scrolled.push(this);
    };
    // The effect defers to rAF; run callbacks straight away.
    vi.stubGlobal("requestAnimationFrame", (cb) => {
      cb();
      return 0;
    });
  });

  for (const target of ["search", "image", "scaleway"]) {
    it(`scrolls to the ${target} section`, async () => {
      render(KeyPage, { props: { mode: "settings", scrollTo: target } });
      // Let the effect re-run once the section elements have bound.
      await new Promise((r) => setTimeout(r, 0));
      expect(
        scrolled.length,
        `nothing scrolled for scrollTo="${target}" — the section element was ` +
          `never seen by the effect`,
      ).toBeGreaterThan(0);
    });
  }

  it("scrolls nowhere when no section was asked for", async () => {
    render(KeyPage, { props: { mode: "settings" } });
    await new Promise((r) => setTimeout(r, 0));
    expect(scrolled.length).toBe(0);
  });
});

describe("KeyPage (settings mode)", () => {
  it("loads and reflects the connected Scaleway key", async () => {
    render(KeyPage, { props: { mode: "settings" } });
    expect(await screen.findByText(/Connected/)).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("get_key_hint");
  });

  it("renders the usage panel with a per-provider breakdown", async () => {
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    // Wait for get_usage_summary to resolve and the panel to render.
    await screen.findByText(/Linkup 5/);
    expect(container.textContent).toContain("OVHcloud 2");
    expect(container.textContent).toContain("Black Forest Labs 1");
    // The three-category total (0.0345 + 0.044 + 0.023 = 0.1015) is shown.
    expect(container.textContent).toContain("0.10");
  });

  it("persists the image provider immediately when the radio is switched", async () => {
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    await screen.findByText(/Connected/); // let the initial loads settle
    invoke.mockClear();

    // Switching from the loaded OVHcloud to Black Forest Labs must save on its
    // own — no separate "Save image settings" click needed.
    const bflRadio = container.querySelector('input[type="radio"][value="bfl"]');
    expect(bflRadio).toBeTruthy();
    await fireEvent.click(bflRadio);

    expect(invoke).toHaveBeenCalledWith(
      "set_image_settings",
      expect.objectContaining({
        settings: expect.objectContaining({ provider: "bfl" }),
      }),
    );
  });

  it("offers a picture size for an engine on this computer, and warns past the suggestion", async () => {
    invoke.mockImplementation((cmd) =>
      Promise.resolve(
        cmd === "get_image_settings"
          ? {
              provider: "custom",
              url: "http://127.0.0.1:1234/v1/images/generations",
              size: "",
              size_suggested: 768,
              memory_gb: 8,
            }
          : cmd in canned
            ? canned[cmd]
            : null,
      ),
    );
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    const hint = await screen.findByTestId("local-size-hint");
    expect(hint.textContent).toMatch(/8 GB of memory, so Sovatela suggests\s+768 × 768/);
    expect(hint.textContent).toMatch(/choose 1024 × 1024 for sharper pictures/);
    expect(hint.textContent).toMatch(/waits up to 10 minutes/);
    expect(screen.queryByTestId("local-size-warning")).toBeNull();

    // Choosing 1024 saves it at once and says what it costs.
    invoke.mockClear();
    const select = container.querySelector("select");
    expect(select.options[0].textContent).toMatch(/Suited to this computer: 768 × 768/);
    await fireEvent.change(select, { target: { value: "1024" } });
    expect(invoke).toHaveBeenCalledWith(
      "set_image_settings",
      expect.objectContaining({ settings: expect.objectContaining({ size: "1024" }) }),
    );
    expect((await screen.findByTestId("local-size-warning")).textContent).toMatch(
      /several minutes/,
    );

    // An endpoint elsewhere has no size choice: it is asked for 1024 × 1024.
    const url = container.querySelector('input[type="url"]');
    await fireEvent.input(url, { target: { value: "https://images.example.eu/v1/images/generations" } });
    expect(screen.queryByTestId("local-size-hint")).toBeNull();
  });

  it("suggests the smallest size when memory could not be read", async () => {
    invoke.mockImplementation((cmd) =>
      Promise.resolve(
        cmd === "get_image_settings"
          ? { provider: "custom", url: "http://localhost:1234/v1/images/generations", size_suggested: 512, memory_gb: 0 }
          : cmd in canned
            ? canned[cmd]
            : null,
      ),
    );
    render(KeyPage, { props: { mode: "settings" } });
    const hint = await screen.findByTestId("local-size-hint");
    expect(hint.textContent).toMatch(/couldn't read how much memory/);
  });

  it("lists Regolo, then IONOS, and saves the IONOS token", async () => {
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    await screen.findByText(/Connected/);
    const radios = [...container.querySelectorAll('input[type="radio"][name="image-provider"]')];
    expect(radios.map((r) => r.value)).toEqual(["regolo", "ionos", "bfl", "ovh", "custom"]);
    invoke.mockClear();

    await fireEvent.click(radios[1]);
    expect(screen.getByText("Create an IONOS Cloud account")).toBeTruthy();
    expect(screen.getByText("Unlock the full version")).toBeTruthy();
    expect(screen.getByText("Generate a token")).toBeTruthy();
    expect(screen.getByText(/Safer: a token that can only make pictures/)).toBeTruthy();

    const field = screen.getByLabelText("IONOS token");
    await fireEvent.input(field, { target: { value: "  eyJ.token  " } });
    // Choosing the radio saved once already, so the button may read "Saved ✓".
    await fireEvent.click(screen.getByRole("button", { name: /^(Save image settings|Saved ✓)$/ }));
    expect(invoke).toHaveBeenCalledWith(
      "set_image_settings",
      expect.objectContaining({
        settings: expect.objectContaining({ provider: "ionos", ionos_key: "eyJ.token" }),
      }),
    );
  });

  it("offers Regolo to everyone, with a pictures-only key, and saves its key", async () => {
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    await screen.findByText(/Connected/);
    const regolo = container.querySelector('input[type="radio"][name="image-provider"][value="regolo"]');
    invoke.mockClear();

    await fireEvent.click(regolo);
    expect(invoke).toHaveBeenCalledWith(
      "set_image_settings",
      expect.objectContaining({ settings: expect.objectContaining({ provider: "regolo" }) }),
    );
    expect(screen.getByText("Create a Regolo account")).toBeTruthy();
    expect(screen.getByText("Make a key for pictures only")).toBeTruthy();
    expect(screen.getByText(/Open to everyone:/)).toBeTruthy();

    invoke.mockClear();
    await fireEvent.input(screen.getByLabelText("Regolo key"), { target: { value: "  sk-regolo  " } });
    await fireEvent.click(screen.getByRole("button", { name: /^(Save image settings|Saved ✓)$/ }));
    const saves = invoke.mock.calls.filter(([c]) => c === "set_image_settings");
    expect(saves).toHaveLength(1);
    expect(saves[0][1].settings).toMatchObject({ provider: "regolo", regolo_key: "sk-regolo" });
    // The field is cleared once saved, and says a key is stored.
    expect(screen.getByLabelText("Regolo key").value).toBe("");
    expect(screen.getByLabelText("Regolo key").placeholder).toMatch(/saved/);
  });

  it("persists the search provider immediately when the radio is switched", async () => {
    const { container } = render(KeyPage, { props: { mode: "settings" } });
    await screen.findByText(/Connected/);
    invoke.mockClear();

    // Switching from the loaded Linkup to Qwant Staan must save on its own.
    const staanRadio = container.querySelector('input[type="radio"][value="staan"]');
    expect(staanRadio).toBeTruthy();
    await fireEvent.click(staanRadio);

    expect(invoke).toHaveBeenCalledWith(
      "set_search_settings",
      expect.objectContaining({
        settings: expect.objectContaining({ provider: "staan" }),
      }),
    );
  });
});

// "Delete all data" ignored every remove_file result and returned success as
// long as it could finish, and the panel showed "Deleted ✓". A chat that could
// not be removed — open in another program, on a synced folder that was
// offline — was reported to the user as gone. On a machine being sold or handed
// on, that is the one failure that has to be visible.
describe("a deletion that did not finish is not reported as done", () => {
  beforeEach(() => {
    ask.mockReset();
    ask.mockResolvedValue(true);
  });

  async function deleteAll() {
    render(KeyPage, { props: { mode: "settings" } });
    await screen.findByText(/Connected/);
    await fireEvent.click(
      screen.getByText(/Delete all chats, projects & memory…/),
    );
  }

  it("shows Deleted ✓ when everything really went", async () => {
    await deleteAll();
    expect(await screen.findByText("Deleted ✓")).toBeTruthy();
    expect(document.querySelector(".warn-text")).toBeNull();
  });

  it("shows what is still on the device when some of it survived", async () => {
    invoke.mockImplementation((cmd) => {
      if (cmd === "delete_all_data") {
        return Promise.reject(
          new Error(
            "1 item could not be deleted and is still on this device:\n\n  /Users/x/Sovatela/a-chat.json\n",
          ),
        );
      }
      return Promise.resolve(cmd in canned ? canned[cmd] : null);
    });

    await deleteAll();

    const warned = await screen.findByRole("alert");
    expect(warned.textContent).toContain("could not be deleted");
    // The path, because the user has to be able to go and look.
    expect(warned.textContent).toContain("a-chat.json");
    // And never both at once.
    expect(screen.queryByText("Deleted ✓")).toBeNull();
  });
});

// W1 of the 1.10.6 review: the home folder is refused as a workspace now. One
// chosen before 1.10.7 stays in the settings rather than being changed behind
// the person's back, so Settings is where they learn it is off, and why.
describe("a saved workspace that is no longer allowed says so", () => {
  it("shows why the folder is not used", async () => {
    invoke.mockImplementation((cmd) => {
      if (cmd === "get_workspace_dir") return Promise.resolve("/Users/someone");
      if (cmd === "workspace_problem")
        return Promise.resolve("/Users/someone is your home folder, or contains it.");
      return Promise.resolve(cmd in canned ? canned[cmd] : null);
    });
    render(KeyPage, { props: { mode: "settings" } });
    expect(await screen.findByText(/This folder is not used: .*home folder/)).toBeTruthy();
  });

  it("says nothing when the folder is fine", async () => {
    invoke.mockImplementation((cmd) => {
      if (cmd === "get_workspace_dir") return Promise.resolve("/Users/someone/Documents/ai");
      if (cmd === "workspace_problem") return Promise.resolve("");
      return Promise.resolve(cmd in canned ? canned[cmd] : null);
    });
    render(KeyPage, { props: { mode: "settings" } });
    await screen.findByText("/Users/someone/Documents/ai");
    expect(screen.queryByText(/This folder is not used/)).toBeNull();
  });
});

// I4 of the 1.10.6 review: a read that failed used to be swallowed, so a
// corrupt settings file showed defaults as though they were saved.
describe("a setting that could not be read is named", () => {
  it("says which, and that nothing was changed", async () => {
    invoke.mockImplementation((cmd) => {
      if (cmd === "get_search_settings") return Promise.reject("settings.json is not valid JSON");
      if (cmd === "get_history_settings") return Promise.reject("permission denied");
      return Promise.resolve(cmd in canned ? canned[cmd] : null);
    });
    render(KeyPage, { props: { mode: "settings" } });
    const alert = await screen.findByText(/Some settings could not be read/);
    expect(alert.closest("[role=alert]")).toBeTruthy();
    expect(await screen.findByText(/Web search: settings.json is not valid JSON/)).toBeTruthy();
    expect(screen.getByText(/Chat history: permission denied/)).toBeTruthy();
    expect(alert.textContent).toContain("Nothing has been changed");
  });

  it("shows nothing when every read succeeds", async () => {
    render(KeyPage, { props: { mode: "settings" } });
    await screen.findByText(/Connected/);
    expect(screen.queryByText(/Some settings could not be read/)).toBeNull();
  });
});
