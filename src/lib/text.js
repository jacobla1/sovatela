// Assistant-reply text processing, extracted from Chat.svelte so the test
// suite can cover it directly: leaked-markup cleanup, artifact splitting,
// and sanitized markdown rendering.
import { marked } from "marked";
import DOMPurify from "dompurify";

marked.setOptions({ gfm: true, breaks: true });

// Every link says where it really goes, on hover. The window has no status bar,
// so a reply could show one address as a link's text and lead to another (the
// 1.10.6 review, L1). Set after sanitising, over any title the reply wrote, so
// the reply cannot choose what this says. Opening a link whose text names a
// different host also asks first, in Rust.
DOMPurify.addHook("afterSanitizeAttributes", (node) => {
  if (node.tagName !== "A" || !node.hasAttribute("href")) return;
  try {
    const u = new URL(node.getAttribute("href"));
    const where = `${u.host}${u.pathname === "/" ? "" : u.pathname}`;
    node.setAttribute("title", `Opens ${where.length > 80 ? `${where.slice(0, 80)}…` : where}`);
  } catch {
    node.removeAttribute("title");
  }
});

// Hide reasoning/tool markup some models leak (<think>…</think>, <tool_call>…).
export function cleanText(text) {
  let s = text.replace(/<think>[\s\S]*?<\/think>/g, "");
  const t = s.indexOf("<think>"); // unclosed (still streaming)
  if (t !== -1) s = s.slice(0, t);
  const tc = s.indexOf("<tool_call>");
  if (tc !== -1) s = s.slice(0, tc);
  s = s.replace(/<\/think>/g, ""); // orphan close tags from a reasoning loop
  return s;
}

// Would this reply render as anything at all? A stream that has only produced
// reasoning markup so far cleans down to nothing, which is what tells the UI to
// keep showing a working indicator. Cheaper than parseParts (no fence scan, no
// array building) because the streaming path calls it per token.
export function hasVisibleText(text) {
  return cleanText(text || "").trim() !== "";
}

// Which fenced blocks become artifacts. **An allowlist: anything not named here
// stays in the message.**
//
// This was a denylist of four labels — `text`, `txt`, `plain`, `plaintext` —
// written after a walkthrough found the app filing a scanned contract's own
// text as an artifact, so what a person saw was a chip offering to "run" their
// contract with the quotation hidden behind it. That fix closed the four labels
// it named and left every other one open. An external review then found the
// next one in about a minute: a model quoting a document as ```markdown, ```md
// or ```quote put it straight back behind the chip.
//
// A denylist of things that are not code cannot be finished. There is no end to
// the labels a model may reach for when quoting prose — `quote`, `output`,
// `log`, `email`, `transcript`, a language name in another language — and every
// one of them is found the same way, by someone losing their own text. So the
// default is inverted: an unrecognised label is *not* an artifact, and the worst
// case for a missing entry below is that a code block renders inline in the
// message instead of in the side panel. That is a smaller harm, and a visible
// one, rather than a document disappearing behind a button.
//
// Two sets, because they earn their place differently.
//
// `RENDERABLE` is what the panel can actually display, and it must stay in step
// with `renderable` and `DOCUMENTS` in `Artifact.svelte` — a test fails if they
// diverge.
const RENDERABLE = new Set(["html", "svg", "docx", "xlsx", "pptx"]);

// `CODE` is everything else the panel is still worth opening for. It cannot
// render these, but it shows them in a scrollable pane with a Copy button,
// which is the reason not to simply allow `RENDERABLE` and be done: that would
// have quietly removed the side panel from every code block in the app, which
// is a regression nobody asked for and which no test here would have caught.
//
// Prose labels are deliberately absent — `markdown`, `md`, `quote`, `text`,
// `log`, `output`, `csv`, `email`. A model quoting a document reaches for those,
// and a person quoting a document needs to see it.
//
// **Missing an entry costs a code block its side panel, and that is the whole
// cost.** It renders inline instead: visible, selectable, one Copy button
// further away. That asymmetry is the design — a wrong guess about prose loses
// someone's document behind a chip, a wrong guess about code is a mild
// inconvenience — so the list is generous and grows without ceremony.
//
// Review of 1.8.6 found `c#` and `f#` missing, which models emit far more often
// than `cs` and `fsharp`, along with a dozen others below. Fifteen labels went
// inline that should not have.
const CODE = new Set([
  "javascript", "js", "jsx", "mjs", "cjs",
  "typescript", "ts", "tsx",
  "python", "py", "rust", "rs", "go", "golang",
  "java", "kotlin", "kt", "swift", "objc", "objective-c", "objectivec",
  "c", "h", "cpp", "c++", "cc", "hpp", "cs", "csharp", "c#",
  "fsharp", "f#", "vb", "vbnet", "vb.net", "basic", "pascal", "delphi",
  "php", "ruby", "rb", "perl", "lua", "r", "scala", "haskell", "hs",
  "elixir", "erlang", "clojure", "dart", "zig", "nim", "ocaml",
  "julia", "matlab", "octave", "fortran", "cobol", "ada", "groovy",
  "solidity", "verilog", "vhdl", "asm", "assembly", "nasm", "wasm", "wat",
  "lisp", "scheme", "racket", "elm", "purescript", "crystal", "tcl", "awk",
  "sh", "bash", "zsh", "shell", "fish", "powershell", "ps1", "bat", "cmd",
  "sql", "tsql", "plsql", "graphql", "regex", "proto", "protobuf", "prisma",
  "css", "scss", "sass", "less", "stylus",
  "vue", "svelte", "astro", "erb", "ejs", "jinja", "jinja2", "handlebars", "hbs",
  "json", "jsonc", "json5", "yaml", "yml", "toml", "ini", "xml", "xsl", "xslt",
  "latex", "tex", "bibtex", "mermaid", "dot", "graphviz", "puml", "plantuml",
  "dockerfile", "makefile", "cmake", "nix", "terraform", "hcl", "gradle",
  "diff", "patch",
]);

const isArtifactLang = (lang) => RENDERABLE.has(lang) || CODE.has(lang);

// The info string after the backticks: a language, then an optional title.
//
// Split on any whitespace, not on a literal space. Written as `indexOf(" ")`,
// a tab between the two made the language `"python\ttitle"`, which matches
// nothing in either set above — so ```python<TAB>Fibonacci rendered inline
// while ```python Fibonacci opened the panel. Two spellings of the same fence,
// two behaviours. Found by review of 1.8.6.
//
// A fence with no language at all lands on "text", which is not an artifact.
function splitInfo(raw) {
  const info = (raw || "").trim();
  const at = info.search(/\s/);
  const lang = (at === -1 ? info : info.slice(0, at)).toLowerCase() || "text";
  const title = at === -1 ? "" : info.slice(at + 1).trim();
  return [lang, title];
}

// Split an assistant message into plain text and renderable artifacts
// (```html / ```svg fenced blocks). Incomplete blocks stay as text until closed.
// A block that is not code stays in the text, where the markdown renderer makes
// it an ordinary code block: visible, selectable, and not offered as something
// to run.
// The closing lines the app adds to a reply that ended early: an error or a
// warning, the length-limit note from the search loop, a stop. When a reply
// ends inside an artifact, the line lands inside the open fence.
const ENDINGS = ["\n\n⚠️ ", "\n\n_(Answer cut off", "\n\n⏹ "];

// A pending artifact whose reply is over will never be finished: the source
// without the app's closing line, and the reason, which says how to get the
// finished thing. Shown as text, never run. The iPhone and iPad app does the
// same (ArtifactCard.unfinished).
//
// The reason used to be the closing line as it was ("Answer cut off at the
// length limit — ask me to continue."), and continuing half an artifact in a
// new message does not make it run. Each reason now names the button that
// gets a whole one (owner, 2026-12-23).
export const UNFINISHED_CUT =
  "The reply reached its length limit before this was finished: the model's thinking and its writing share one limit, and this needed more. Write it shorter asks for all of it again, written to fit in one reply.";
export const UNFINISHED_ENDED =
  "The reply ended before this was finished: it was stopped, or ended early. Try again has it written again; if it stops short again, ask for a smaller version.";
export const UNFINISHED_STOPPED = "Stopped before this was finished. Try again has it written again.";

export function unfinishedArtifact(code) {
  let at = -1;
  for (const e of ENDINGS) at = Math.max(at, code.lastIndexOf(e));
  if (at < 0) return { code, why: UNFINISHED_ENDED };
  const ending = code.slice(at).trim();
  let why;
  if (ending.startsWith("_(Answer cut off")) why = UNFINISHED_CUT;
  else if (ending.startsWith("⏹")) why = UNFINISHED_STOPPED;
  else why = ending.replace(/^⚠️\s*/u, "");
  return { code: code.slice(0, at), why };
}

// How a finished reply fell short, for the button that gets the rest:
// "artifact" when it ends inside an artifact that reached the length limit
// (asked for again, written to fit); "cut" when an answer reached the length
// limit or its connection dropped mid-reply with something already shown
// (continued from where it stopped); null otherwise, a stop included, which
// Try again already covers.
export function shortfall(text) {
  if (!text) return null;
  const parts = parseParts(text);
  const last = parts[parts.length - 1];
  const cut = /\n\n_\(Answer cut off at the length limit/.test(text);
  if (last?.type === "artifact" && last.pending) {
    return cut ? "artifact" : null;
  }
  if (cut) return "cut";
  const dropped = text.lastIndexOf("\n\n⚠️ ");
  if (dropped > 0 && /dropped mid-reply|stopped responding mid-reply/.test(text.slice(dropped))) {
    return cleanText(text.slice(0, dropped)).trim() ? "cut" : null;
  }
  return null;
}

// The reply without the artifact it ends inside, when there is one: the
// backend is writing that artifact again in parts (`write_artifact_in_parts`)
// and the half that was streamed is replaced by the whole one.
export function dropOpenArtifact(text) {
  const clean = cleanText(text || "");
  const fences = [...clean.matchAll(/^[ \t]*```/gm)];
  if (fences.length % 2 === 0) return clean;
  return clean.slice(0, fences[fences.length - 1].index).trimEnd();
}

// What those buttons send, as the person's next message: visible in the chat,
// so it is plain what was asked.
export const CONTINUE_PROMPT =
  "Your last reply was cut off. Continue exactly where it stopped, without repeating anything already written.";
export const REWRITE_PROMPT =
  "Your last reply reached its length limit before the artifact was finished. Write the whole artifact again from the start, more compactly so it fits in one reply: shorter code, plain styling, no comments, and data trimmed if it must be. Start writing it straight away.";

/**
 * The request "Ask to fix it" puts in the message box when an artifact stops
 * with an error. Put there, not sent: the error is the page's own text, and
 * the page was written by the model, so the person reads what goes back
 * before it does. One line, capped.
 */
export function fixPrompt(title, error) {
  const message = String(error?.message ?? "")
    .replace(/\s+/g, " ")
    .slice(0, 300)
    .trim();
  const where = error?.line ? ` at line ${error.line}` : "";
  const name = title ? ` "${String(title).replace(/\s+/g, " ").slice(0, 120)}"` : "";
  return (
    `The artifact${name} stops with this error when it runs${where}: ${message}. ` +
    `Find the cause, fix it, and write the whole corrected artifact again.`
  );
}

export function parseParts(text) {
  text = cleanText(text);
  const parts = [];
  const re = /```([^\n]*)\r?\n([\s\S]*?)```/g;
  let last = 0;
  let m;
  while ((m = re.exec(text)) !== null) {
    // Info string can carry a title after the language, e.g. ```html Bar chart
    const [lang, title] = splitInfo(m[1]);
    // Left in the surrounding text run: `last` is not advanced, so the fence
    // and its contents reach the markdown renderer intact.
    if (!isArtifactLang(lang)) continue;
    if (m.index > last)
      parts.push({ type: "text", content: text.slice(last, m.index) });
    parts.push({ type: "artifact", lang, code: m[2], title });
    last = re.lastIndex;
  }
  const rest = text.slice(last);
  if (rest) {
    // A fence opened but not yet closed (still streaming): surface it as a
    // *pending* artifact so the chat shows a "Building…" placeholder instead of
    // dumping the raw code, which then vanishes once the fence closes.
    const open = /```([^\n]*)\r?\n([\s\S]*)$/.exec(rest);
    if (open) {
      const [lang, title] = splitInfo(open[1]);
      if (!isArtifactLang(lang)) {
        // Still arriving, and not code: show it as it comes rather than as a
        // "Building…" placeholder for something that will never be built.
        parts.push({ type: "text", content: rest });
        return parts;
      }
      // Prose above is returned as one intact run. Split the prefix only for
      // an artifact, otherwise the introduction appears twice while streaming.
      if (open.index > 0)
        parts.push({ type: "text", content: rest.slice(0, open.index) });
      parts.push({ type: "artifact", lang, code: open[2], title, pending: true });
    } else {
      parts.push({ type: "text", content: rest });
    }
  }
  return parts;
}

// ---------- A message's research steps ----------
// The steps a research turn took, as the chat view may draw them. `steps`
// reaches the view from saved and imported chats as well as from the stream,
// and an array-like object such as `{"length": 1000000000}` made its loops ask
// for a billion rows (independent review of 1.10.4, F1). The importer refuses
// one now; this is the second line, for a chat that arrives some other way:
// only a real array of strings, and no more than an importer would accept.
export const MAX_SHOWN_STEPS = 1000;
export function stepsOf(m) {
  return Array.isArray(m?.steps)
    ? m.steps.slice(0, MAX_SHOWN_STEPS).filter((s) => typeof s === "string")
    : [];
}

// ---------- Markdown rendering (assistant text only) ----------
// Fenced code blocks never reach this — parseParts extracts them as
// artifacts first — so this handles prose: headings, lists, inline code,
// links, tables. Output is sanitized against the two lists below before
// {@html}; the strict window CSP is the second line of defense.
//
// **The `style` attribute is forbidden, and that is the point of this list.**
// Forbidding the <style> element alone was not enough: the attribute survived,
// and the window's CSP allows inline style, so a reply could carry
// `style="position:fixed;inset:0;z-index:999999;background:#fff"` and paint
// itself over the whole application. No script is involved, so nothing here
// was a sandbox escape — it was something better suited to the attacker:
// a pixel-perfect fake of an app whose entire proposition is that you can
// trust what it shows you. Put a plausible "your key has expired, sign in
// again" on it and a link beside it, and the phishing page is the app itself.
//
// This is reachable without a compromised provider. A poisoned search result
// or an uploaded document can instruct the model to emit that markup, and the
// model has no reason to refuse.
//
// So the attributes below are an allowlist of what prose actually needs.
// `class` and `id` go too: `class` would let injected markup borrow the app's
// own styling to look native, and `id` can collide with real elements and
// break `aria-*`/label associations. Layout attributes on tables go for the
// same reason as `style` — they position things.
const ALLOWED_TAGS = [
  "p", "br", "hr", "span", "div", "blockquote", "pre", "code",
  "strong", "em", "b", "i", "u", "s", "del", "ins", "mark", "sub", "sup",
  "h1", "h2", "h3", "h4", "h5", "h6",
  "ul", "ol", "li", "dl", "dt", "dd",
  "table", "thead", "tbody", "tfoot", "tr", "th", "td", "caption",
  "a", "img",
];

// Deliberately short. `start` is what Markdown writes for a numbered list
// that does not begin at 1.
const ALLOWED_ATTR = [
  "href", "title", "alt", "src", "colspan", "rowspan", "lang", "dir", "start",
];

// Schemes: http(s) only. `open_external` in Rust refuses anything else, so an
// `ftp:` or `mailto:` link was a link that did nothing when clicked. This is
// DOMPurify's own default pattern with its scheme list cut down, not a
// pattern of whole URLs: DOMPurify tests *every* allowed attribute outside its
// URI-safe set against it, so a narrower pattern also strips `start="3"`,
// `lang` and `colspan`. Plain values and scheme-less references pass, as they
// do by default. Images may also be `data:` URIs, which DOMPurify allows for
// `img` separately from this pattern.
const ALLOWED_URI_REGEXP = /^(?:https?:|[^a-z]|[a-z+.-]+(?:[^a-z+.\-:]|$))/i;

// **What reaches the parser is bounded first, and a parse that fails anyway
// still renders.** marked recurses once per level of nesting, so a reply of
// 15,000 `>` or 12,000 `- ` overflowed WebKit's stack and threw. Nothing caught
// it: the `{@html}` update was abandoned and the node kept whatever it held
// before, which after switching chats was **another chat's reply**, shown here
// with Copy and Try again under it (the 1.10.6 review, R3). Unmatched emphasis
// delimiters cost quadratic time within a paragraph instead: 4,000 took 1.6
// seconds in Node, and the window does nothing else meanwhile. Such text comes
// from an imported chat or from a reply steered by a page the model read; no
// real reply is nested twenty deep or carries a thousand stray asterisks in
// one paragraph. So nesting is cut at MAX_NESTING, a paragraph over
// MAX_DELIMITERS turns the whole reply into plain text, and anything that
// still throws does the same, saying so. Fenced code is left alone by both
// checks, since marked does not parse inside it.
const MAX_NESTING = 20;
const MAX_DELIMITERS = 1000;

// One container marker at the start of a line: a quote, or a list item.
const CONTAINER = /^ {0,3}(?:>[ \t]?|(?:[-*+]|\d{1,9}[.)])(?:[ \t]+|$))/;

function capNesting(line) {
  let rest = line;
  let kept = "";
  let depth = 0;
  for (let m = rest.match(CONTAINER); m && m[0]; m = rest.match(CONTAINER)) {
    if (depth < MAX_NESTING) kept += m[0];
    depth += 1;
    rest = rest.slice(m[0].length);
  }
  return depth > MAX_NESTING ? kept + rest : line;
}

// The text marked will parse, or null when it should not be parsed at all.
export function boundMarkdown(text) {
  const out = [];
  let fence = null;
  let delimiters = 0;
  for (const line of text.split("\n")) {
    const f = line.match(/^ {0,3}(`{3,}|~{3,})/);
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length) fence = null;
      out.push(line);
      continue;
    }
    if (f) {
      fence = f[1];
      out.push(line);
      continue;
    }
    if (!line.trim()) delimiters = 0;
    delimiters += line.match(/[*_~]/g)?.length ?? 0;
    if (delimiters > MAX_DELIMITERS) return null;
    out.push(capNesting(line));
  }
  return out.join("\n");
}

const escapeHtml = (s) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// The reply as it was written, with a sentence saying why it looks that way.
// Escaped rather than sanitised: there is no markup left to sanitise.
function plainReply(text, why) {
  const paragraphs = text
    .split(/\n\s*\n/)
    .filter((p) => p.trim())
    .map((p) => `<p>${escapeHtml(p).replace(/\n/g, "<br>")}</p>`);
  return `<p><em>${why}</em></p>${paragraphs.join("")}`;
}

export function renderMd(text) {
  const bounded = boundMarkdown(text);
  if (bounded === null) {
    return plainReply(
      text,
      "This reply carries more formatting than can be shown safely, so it is shown as plain text.",
    );
  }
  try {
    return sanitize(marked.parse(bounded, { async: false }));
  } catch {
    return plainReply(text, "This reply could not be formatted, so it is shown as plain text.");
  }
}

// **These lists are the only ones in force.** Until the 1.10.2 launch review
// found it, this call also passed `USE_PROFILES: { html: true }`, and in
// DOMPurify a profile *replaces* ALLOWED_TAGS and ALLOWED_ATTR with its own
// full list. Only FORBID_TAGS and FORBID_ATTR were taking effect, so
// `<dialog open>`, `popover`, `<details>`, `<font>`, `<marquee>`, autoplaying
// `<video>`, `tabindex`, `download` and `ftp:` links all survived. A reply
// could put a dialog over the conversation. No script ran and nothing was
// fetched, but it was the spoofing the paragraph above exists to prevent.
function sanitize(html) {
  return DOMPurify.sanitize(html, {
    ALLOWED_TAGS,
    ALLOWED_ATTR,
    ALLOWED_URI_REGEXP,
    // Belt and braces: these are already absent from the allowlist, but naming
    // them means a future widening of ALLOWED_TAGS cannot quietly readmit them.
    FORBID_TAGS: ["style", "form", "input", "button", "select", "textarea", "iframe"],
    FORBID_ATTR: ["style", "class", "id", "width", "height", "align", "bgcolor", "target"],
  });
}
