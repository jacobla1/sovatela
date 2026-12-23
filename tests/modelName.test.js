import { describe, it, expect } from "vitest";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { MODEL_NAME } from "../src/lib/model.js";

const root = join(import.meta.dirname, "..");
const read = (...p) => readFileSync(join(root, ...p), "utf8");

// The interface writes the model's name, version included, from one constant
// (register § 7, 1.10.9). These tie it to what the app actually requests, and
// to the two places that cannot import it.
describe("the model's name", () => {
  it("is the model the app requests", () => {
    const id = read("src-tauri", "src", "glm.rs").match(/pub const DEFAULT_MODEL: &str = "glm-([0-9.]+)";/)[1];
    expect(MODEL_NAME).toBe(`GLM-${id}`);
  });

  it("is in the window title, in all three places that set it", () => {
    expect(read("index.html")).toContain(`<title>Sovatela — ${MODEL_NAME}</title>`);
    const conf = JSON.parse(read("src-tauri", "tauri.conf.json"));
    expect(conf.app.windows[0].title).toBe(`Sovatela — ${MODEL_NAME}`);
    // Windows makes the window itself (artifact_net.rs), from this copy.
    const windows = JSON.parse(read("src-tauri", "tauri.windows.conf.json"));
    expect(windows.app.windows[0].title).toBe(`Sovatela — ${MODEL_NAME}`);
  });

  it("is never written out by hand in the interface", () => {
    // A bare "GLM-5.3" in a component is the next stale name. Comments are
    // allowed to say what they mean.
    const dir = join(root, "src", "lib");
    const offenders = readdirSync(dir)
      .filter((f) => f.endsWith(".svelte") || (f.endsWith(".js") && f !== "model.js"))
      .filter((f) => {
        const code = read("src", "lib", f)
          .replace(/<!--[\s\S]*?-->/g, "")
          .replace(/\/\*[\s\S]*?\*\//g, "")
          .replace(/^\s*\/\/.*$/gm, "");
        return /GLM-\d/.test(code);
      });
    expect(offenders).toEqual([]);
  });
});
