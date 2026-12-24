import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  cleanText,
  CONTINUE_PROMPT,
  hasVisibleText,
  parseParts,
  renderMd,
  REWRITE_PROMPT,
  dropOpenArtifact,
  shortfall,
  unfinishedArtifact,
  UNFINISHED_CUT,
  UNFINISHED_ENDED,
  UNFINISHED_STOPPED,
} from "../src/lib/text.js";

describe("cleanText", () => {
  it("strips closed think blocks", () => {
    expect(cleanText("<think>planning</think>The answer.")).toBe("The answer.");
    expect(cleanText("a<think>x</think>b<think>y</think>c")).toBe("abc");
  });

  it("truncates at an unclosed think block (still streaming)", () => {
    expect(cleanText("Answer so far<think>now reasoning")).toBe("Answer so far");
  });

  it("truncates at a leaked tool call", () => {
    expect(cleanText('Done.<tool_call>web_search{"query":"x"}')).toBe("Done.");
  });

  it("removes orphan close tags from a reasoning loop", () => {
    expect(cleanText("a</think>b</think>c")).toBe("abc");
  });

  it("passes clean text through unchanged", () => {
    expect(cleanText("Just a normal reply.")).toBe("Just a normal reply.");
  });
});

describe("hasVisibleText", () => {
  it("is false while only reasoning has streamed", () => {
    expect(hasVisibleText("<think>still working on it")).toBe(false);
    expect(hasVisibleText("<think>done thinking</think>")).toBe(false);
    expect(hasVisibleText("<think>a</think>   \n  ")).toBe(false);
  });

  it("is false for empty or missing text", () => {
    expect(hasVisibleText("")).toBe(false);
    expect(hasVisibleText(undefined)).toBe(false);
    expect(hasVisibleText(null)).toBe(false);
  });

  it("is true once real answer text follows the reasoning", () => {
    expect(hasVisibleText("<think>planning</think>The answer.")).toBe(true);
  });

  it("is true for an artifact fence that has only just opened", () => {
    // Renders as a "Building…" chip, so the working indicator must stand down.
    expect(hasVisibleText("```html Bar chart\n<div>")).toBe(true);
  });

  it("is false for a leaked tool call with nothing before it", () => {
    expect(hasVisibleText('<tool_call>web_search{"query":"x"}')).toBe(false);
  });
});

describe("parseParts", () => {
  it("splits text around an artifact and keeps surrounding prose", () => {
    const parts = parseParts("Before\n```html My chart\n<h1>hi</h1>\n```\nAfter");
    expect(parts).toEqual([
      { type: "text", content: "Before\n" },
      { type: "artifact", lang: "html", code: "<h1>hi</h1>\n", title: "My chart" },
      { type: "text", content: "\nAfter" },
    ]);
  });

  it("parses language and optional title from the fence info string", () => {
    const [artifact] = parseParts("```SVG\n<svg/>\n```");
    expect(artifact.lang).toBe("svg"); // lowercased
    expect(artifact.title).toBe("");
    const [titled] = parseParts("```html Bar chart of GDP\n<div/>\n```");
    expect(titled.title).toBe("Bar chart of GDP");
  });

  it("surfaces an incomplete fence as a pending artifact (streaming)", () => {
    const parts = parseParts("streaming…\n```html\n<div>partial");
    expect(parts).toEqual([
      { type: "text", content: "streaming…\n" },
      { type: "artifact", lang: "html", code: "<div>partial", title: "", pending: true },
    ]);
  });

  it("does not treat a bare unclosed backtick run as a pending artifact", () => {
    // No newline after the fence info yet — still just text.
    const parts = parseParts("almost there ```htm");
    expect(parts).toEqual([{ type: "text", content: "almost there ```htm" }]);
  });

  it("leaves a bare fence in the message rather than making it an artifact", () => {
    // This asserted the opposite until 1.8.5: a bare fence became an artifact
    // labelled "text". That was fine while models only fenced code. Once the
    // app could read scanned documents they began fencing *quoted pages*, and
    // the result was a chip offering to run the contents of someone's
    // contract, with the text hidden behind it. A person found it in the first
    // minute of the release walkthrough.
    //
    // So the expectation changed on purpose, and this is what replaces it.
    const parts = parseParts("```\nplain\n```");
    expect(parts.some((p) => p.type === "artifact")).toBe(false);
    expect(parts.some((p) => p.type === "text" && p.content.includes("plain"))).toBe(true);
  });

  it("cleans leaked markup before splitting", () => {
    const parts = parseParts("<think>x</think>ok\n```html\n<p/>\n```");
    expect(parts[0]).toEqual({ type: "text", content: "ok\n" });
  });
});

// renderMd output lands in {@html} — DOMPurify is the single sanitization
// layer in front of it (the window CSP is the backstop), so this suite pins
// down what must never get through.
describe("renderMd sanitization", () => {
  it("renders normal markdown", () => {
    const html = renderMd("**bold** and [a link](https://example.com)");
    expect(html).toContain("<strong>bold</strong>");
    expect(html).toContain('href="https://example.com"');
  });

  it("removes script tags", () => {
    const html = renderMd('hello <script>alert(1)</script> world');
    expect(html).not.toContain("<script");
    expect(html).not.toContain("alert(1)");
  });

  it("strips event handlers from elements", () => {
    const html = renderMd('<img src="x" onerror="alert(1)">');
    expect(html).not.toContain("onerror");
  });

  it("neutralizes javascript: hrefs", () => {
    const html = renderMd("[click](javascript:alert(1))");
    expect(html).not.toContain("javascript:");
  });

  it("drops SVG payloads (html profile only)", () => {
    const html = renderMd('<svg onload="alert(1)"><circle/></svg>');
    expect(html).not.toContain("<svg");
    expect(html).not.toContain("onload");
  });

  it("drops style tags and iframes", () => {
    expect(renderMd("<style>*{display:none}</style>x")).not.toContain("<style");
    expect(renderMd('<iframe src="https://evil.example"></iframe>')).not.toContain(
      "<iframe",
    );
  });

  // The September 2026 review's payload, kept verbatim. The <style> element was
  // forbidden and the style *attribute* was not, so a reply could cover the
  // entire window and impersonate the application. No script is needed for
  // that, and the window's CSP allows inline style, so neither of the two
  // layers in front of this stopped it.
  describe("model output cannot paint over the application", () => {
    it("strips the demonstrated fixed-position overlay", () => {
      const html = renderMd(
        '<div style="position:fixed;inset:0;z-index:999999;background:white">' +
          "Your Scaleway key has expired. " +
          '<a href="https://evil.example/signin">Sign in again</a></div>',
      );
      expect(html, "the overlay's style attribute survived").not.toContain("style=");
      expect(html).not.toContain("position:fixed");
      expect(html).not.toContain("z-index");
      // The text and the link may remain — they are ordinary prose. What must
      // not remain is the ability to position them over the interface.
    });

    it("strips positioning however it is spelled", () => {
      for (const payload of [
        '<p style="position:absolute;top:0;left:0">x</p>',
        '<span STYLE="position:FIXED;inset:0">x</span>',
        '<div style = "position : fixed ; inset : 0">x</div>',
        '<table style="position:fixed"><tr><td>x</td></tr></table>',
      ]) {
        const html = renderMd(payload);
        expect(html, `style survived: ${payload}`).not.toMatch(/style\s*=/i);
        expect(html, `position survived: ${payload}`).not.toMatch(/position\s*:/i);
      }
    });

    // class would let injected markup borrow the app's own look; id can
    // collide with real elements and break label/aria associations.
    it("does not let a reply borrow the app's classes or ids", () => {
      const html = renderMd('<div class="composer" id="send">x</div>');
      expect(html).not.toMatch(/class\s*=/i);
      expect(html).not.toMatch(/\bid\s*=/i);
    });

    it("still renders the prose people actually get", () => {
      const html = renderMd(
        "# Heading\n\nSome **bold** text, `code`, and a [link](https://example.com).\n\n" +
          "| a | b |\n| --- | --- |\n| 1 | 2 |\n\n- one\n- two\n",
      );
      expect(html).toContain("<h1>");
      expect(html).toContain("<strong>bold</strong>");
      expect(html).toContain("<code>code</code>");
      expect(html).toContain('href="https://example.com"');
      expect(html).toContain("<table>");
      expect(html).toContain("<li>one</li>");
    });
  });

  it("drops form/input phishing surfaces beyond the html profile defaults", () => {
    const html = renderMd('<math><mi xlink:href="data:x">m</mi></math>');
    expect(html).not.toContain("<math"); // MathML profile is off
  });
});

// The 1.10.2 launch review's S3. `USE_PROFILES` replaced the allowlists with
// DOMPurify's full HTML profile, so everything below survived although none of
// it is on the lists. Each one is here so that a profile, or a widened list,
// cannot quietly readmit it.
describe("the allowlist is the only list in force", () => {
  const survivedBefore = [
    ["<dialog open>x</dialog>", /<dialog/],
    ['<div popover="manual">x</div>', /popover/],
    ["<details open><summary>s</summary>x</details>", /<details|<summary/],
    ['<font size="7" color="red">x</font>', /<font/],
    ["<marquee>x</marquee>", /<marquee/],
    ["<center>x</center>", /<center/],
    ["<big>x</big>", /<big/],
    ['<video autoplay poster="p.png"></video>', /<video|autoplay/],
    ["<audio autoplay></audio>", /<audio/],
    ['<picture><source srcset="a.png"></picture>', /<picture|<source|srcset/],
    ['<table background="b.png" border="9" cellpadding="9"><tr><td>x</td></tr></table>', /background|border|cellpadding/],
    ['<p tabindex="1" draggable="true" inert hidden>x</p>', /tabindex|draggable|inert|hidden/],
    ['<a href="https://e.example" download rel="opener">x</a>', /download|rel=/],
    ['<img src="data:image/png;base64,AA" usemap="#m">', /usemap/],
  ];
  for (const [input, gone] of survivedBefore) {
    it(`removes ${input.slice(0, 40)}`, () => {
      expect(renderMd(input)).not.toMatch(gone);
    });
  }

  it("keeps only web links and in-page anchors", () => {
    expect(renderMd("[f](ftp://e.example/x)")).not.toContain("ftp:");
    expect(renderMd("[m](mailto:a@e.example)")).not.toContain("mailto:");
    expect(renderMd("[w](https://e.example)")).toContain('href="https://e.example"');
    expect(renderMd("[h](http://e.example)")).toContain('href="http://e.example"');
  });

  it("still renders what prose needs", () => {
    const html = renderMd(
      "# Title\n\n3. three\n4. four\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n> quote\n\n`code` ~~gone~~",
    );
    for (const tag of ["<h1", "<ol", "<li", "<table", "<td", "<blockquote", "<code", "<del"]) {
      expect(html, `${tag} was removed`).toContain(tag);
    }
    expect(html, "a numbered list lost where it starts").toContain('start="3"');
  });

  it("keeps an inline image", () => {
    expect(renderMd("![chart](data:image/png;base64,AA)")).toContain(
      'src="data:image/png;base64,AA"',
    );
  });

  it("does not switch a profile on again", () => {
    const src = readFileSync(join(import.meta.dirname, "../src/lib/text.js"), "utf8");
    const call = src.slice(src.indexOf("export function renderMd"));
    expect(call.slice(0, call.indexOf("\n}\n"))).not.toMatch(/USE_PROFILES/);
  });
});

describe("the link-scheme pattern", () => {
  it("does not strip ordinary attribute values", () => {
    const html = renderMd(
      '<table><tr><td colspan="2" rowspan="1" lang="da" dir="rtl">x</td></tr></table>',
    );
    for (const a of ['colspan="2"', 'rowspan="1"', 'lang="da"', 'dir="rtl"']) {
      expect(html, `${a} was stripped`).toContain(a);
    }
  });
});

// F1 of the independent review of 1.10.4: an imported chat's `steps` was not
// checked, and the view looped over whatever it was.
import { stepsOf, MAX_SHOWN_STEPS } from "../src/lib/text.js";
describe("a message's research steps", () => {
  it("are drawn only from a real array of strings", () => {
    expect(stepsOf({ steps: ["🔎 Searching", "📄 Reading"] })).toEqual(["🔎 Searching", "📄 Reading"]);
    expect(stepsOf({ steps: { length: 1_000_000_000, 0: "x" } })).toEqual([]);
    expect(stepsOf({ steps: "a string" })).toEqual([]);
    expect(stepsOf({ steps: ["ok", 5, { a: 1 }, null] })).toEqual(["ok"]);
    expect(stepsOf({})).toEqual([]);
    expect(stepsOf(null)).toEqual([]);
  });

  it("are capped", () => {
    const many = Array.from({ length: MAX_SHOWN_STEPS + 50 }, (_, i) => `step ${i}`);
    expect(stepsOf({ steps: many })).toHaveLength(MAX_SHOWN_STEPS);
  });

  it("are read only through stepsOf in the chat view", () => {
    const chat = readFileSync(join(import.meta.dirname, "../src/lib/Chat.svelte"), "utf8");
    const template = chat.slice(chat.indexOf("</script>"));
    expect(template, "the template reads m.steps directly again").not.toMatch(/m\.steps/);
  });
});

// L1 of the 1.10.6 review: the window has no status bar, so a link's real
// destination is put in its title, over anything the reply wrote there.
describe("links say where they go", () => {
  it("titles a link with its real host and path", () => {
    const html = renderMd('[https://console.scaleway.com](https://evil.example/login "Scaleway console")');
    const a = new DOMParser().parseFromString(html, "text/html").querySelector("a");
    expect(a.getAttribute("title")).toBe("Opens evil.example/login");
  });

  it("leaves no title on a link it cannot parse", () => {
    const html = renderMd('<a href="/relative" title="spoof">x</a>');
    const a = new DOMParser().parseFromString(html, "text/html").querySelector("a");
    expect(a?.getAttribute("title") ?? null).toBeNull();
  });
});

describe("unfinishedArtifact", () => {
  it("takes the app's closing warning out of the open fence as the reason", () => {
    const parts = parseParts(
      "Here:\n\n```html\n<p>half a page\n\n⚠️ The reply hit its length limit and stops here.",
    );
    const last = parts[parts.length - 1];
    expect(last.pending).toBe(true);
    expect(unfinishedArtifact(last.code)).toEqual({
      code: "<p>half a page",
      why: "The reply hit its length limit and stops here.",
    });
  });

  // Each reason names the button that gets a whole artifact (owner,
  // 2026-12-23): continuing half of one in a new message does not make it run.
  it("turns the length note and a stop into what to press", () => {
    for (const note of [
      "\n\n_(Answer cut off at the length limit for one reply: the model's thinking and its answer share that limit, and this answer needed more. Press Continue and it carries on from here.)_",
      // As 1.10.9 and earlier wrote it, in chats saved then.
      "\n\n_(Answer cut off at the length limit — ask me to continue.)_",
    ]) {
      expect(unfinishedArtifact(`<svg>${note}`)).toEqual({ code: "<svg>", why: UNFINISHED_CUT });
    }
    expect(UNFINISHED_CUT).toContain("Write it shorter");
    expect(unfinishedArtifact("<div>\n\n⏹ Stopped.")).toEqual({ code: "<div>", why: UNFINISHED_STOPPED });
    expect(UNFINISHED_STOPPED).toContain("Try again");
  });

  it("says the reply ended, and what to do, when there is no closing line", () => {
    expect(unfinishedArtifact("<svg><circle")).toEqual({ code: "<svg><circle", why: UNFINISHED_ENDED });
    expect(UNFINISHED_ENDED).toMatch(/^The reply ended before this was finished: .* Try again has it written again/);
  });
});

describe("dropOpenArtifact", () => {
  it("keeps the words and drops the artifact the reply ends inside", () => {
    expect(dropOpenArtifact("Here it is:\n\n```html Cities\n<table><tr>")).toBe("Here it is:");
    expect(dropOpenArtifact("<think>plan ```x</think>Intro\n```html\n<p>")).toBe("Intro");
  });

  it("leaves a reply with no open artifact as it is", () => {
    const done = "Text\n\n```html A\n<p>x</p>\n```\nMore";
    expect(dropOpenArtifact(done)).toBe(done);
    expect(dropOpenArtifact("")).toBe("");
  });
});

describe("shortfall", () => {
  const cut =
    "\n\n_(Answer cut off at the length limit for one reply: the model's thinking and its answer share that limit, and this answer needed more. Press Continue and it carries on from here.)_";

  it("offers to continue an answer that reached the length limit", () => {
    expect(shortfall(`Half of a long answer${cut}`)).toBe("cut");
    expect(UNFINISHED_CUT).toMatch(/thinking and its writing share one limit/);
    expect(shortfall("Half\n\n_(Answer cut off at the length limit — ask me to continue.)_")).toBe("cut");
  });

  it("offers a rewrite for an artifact that reached the length limit", () => {
    expect(shortfall(`Here:\n\n\`\`\`html Cities\n<table><tr>${cut}`)).toBe("artifact");
  });

  it("offers to continue after a connection dropped mid-reply with something shown", () => {
    const drop =
      "\n\n⚠️ The connection to Scaleway dropped mid-reply. Anything that arrived is kept above: Continue picks up from there, and Try again asks for the whole answer again.";
    expect(shortfall(`The first half${drop}`)).toBe("cut");
    expect(shortfall(`<think>only thinking</think>${drop}`)).toBe(null);
  });

  it("offers nothing for a complete reply, a stop or another error", () => {
    expect(shortfall("A complete answer.")).toBe(null);
    expect(shortfall("Here:\n\n```html\n<p>half")).toBe(null); // stopped: Try again covers it
    expect(shortfall("⚠️ Scaleway is limiting requests right now.")).toBe(null);
    expect(shortfall("")).toBe(null);
  });

  it("sends a plain request the person can read", () => {
    expect(CONTINUE_PROMPT).toMatch(/^Your last reply was cut off\. Continue/);
    expect(REWRITE_PROMPT).toMatch(/Write the whole artifact again from the start/);
  });
});

import { fixPrompt } from "../src/lib/text.js";

describe("asking to fix an artifact that stopped with an error", () => {
  it("names the artifact, the error and where it happened, on one line", () => {
    const text = fixPrompt("Interactive periodic table", {
      message: "SyntaxError: Can't create duplicate variable: 'num'",
      line: 97,
    });
    expect(text).toBe(
      `The artifact "Interactive periodic table" stops with this error when it runs at line 97: ` +
        `SyntaxError: Can't create duplicate variable: 'num'. Find the cause, fix it, and write ` +
        `the whole corrected artifact again.`,
    );
  });

  it("keeps a page's own message short and on one line", () => {
    const text = fixPrompt("", { message: "x\n\n".repeat(500), line: 0 });
    expect(text).not.toMatch(/\n/);
    expect(text).toMatch(/^The artifact stops with this error when it runs: x x/);
    expect(text.length).toBeLessThan(440);
  });
});
