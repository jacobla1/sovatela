import { describe, it, expect } from "vitest";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseParts } from "../src/lib/text.js";

// `tests/artifact-vectors.json`: how a reply splits into prose and
// artifacts. The iPhone and iPad port (`ios/Sovatela/Core/Artifacts.swift`)
// is checked against the same answers, which are this function's own:
// `WRITE_ARTIFACT_VECTORS=1 npx vitest run tests/artifactVectors.test.js`
// rewrites them after the inputs change.

const path = join(resolve(import.meta.dirname, ".."), "tests/artifact-vectors.json");
const vectors = JSON.parse(readFileSync(path, "utf8"));

describe("artifact vectors", () => {
  if (process.env.WRITE_ARTIFACT_VECTORS) {
    it("writes the answers", () => {
      for (const c of vectors.parse) c.out = parseParts(c.in);
      writeFileSync(path, JSON.stringify(vectors, null, 2) + "\n");
    });
    return;
  }
  it("parseParts gives the answers in the file", () => {
    expect(vectors.parse.length).toBeGreaterThanOrEqual(15);
    for (const c of vectors.parse) expect(parseParts(c.in), c.in).toEqual(c.out);
  });
});
