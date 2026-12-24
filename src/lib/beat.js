// The heartbeat under a reply that is still coming.
//
// The sidebar's pulsing dot says a chat is working, but not whether anything
// is still arriving, and the reply itself can show nothing new for minutes:
// GLM-5.3 thinks for up to four minutes before its first visible word, and an
// artifact written in parts arrives as a tool call that renders nothing until
// it is whole. The backend sends `Alive` at most once a second while bytes
// arrive from the model, whatever they are, so the window can tell a reply
// that is working from one that has gone quiet, and say which.

import { hasVisibleText } from "./text.js";

/** Silence shorter than this still counts as working: `Alive` is once a second. */
export const WORKING_WITHIN = 4_000;
/** Silence longer than this is said in words, with what can be done about it. */
export const QUIET_AFTER = 30_000;
/** Silence this long is said once to a screen reader too. */
export const TELL_AFTER = 60_000;

/** "0:07", "1:42", "12:05", "1:02:03". */
export function clock(ms) {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

/** "45 s", "2 min", "2 min 10 s". */
function span(ms) {
  const s = Math.floor(ms / 1000);
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  const rest = s % 60;
  return rest ? `${m} min ${rest} s` : `${m} min`;
}

/**
 * What the heartbeat says.
 *
 * `beat` is `{ started, last, stream }`: when the run began, when anything
 * last arrived for it, and whether it is a streamed reply. A picture is one
 * request that answers once, so its silence is not news and is never called
 * quiet. A streamed reply's silence counts from the start, so a request that
 * has not been taken at all is told too.
 *
 * `working` drives the dot: it pulses while things arrive and stops when
 * they do not, which is the point of it.
 */
export function beatState(beat, now) {
  const elapsed = now - beat.started;
  const quiet = now - beat.last;
  const total = clock(elapsed);
  if (!beat.stream) {
    return { working: true, quiet: false, text: `Working · ${total}` };
  }
  if (quiet < WORKING_WITHIN) {
    return { working: true, quiet: false, text: `The model is working · ${total}` };
  }
  if (quiet < QUIET_AFTER) {
    return { working: false, quiet: false, text: `Waiting for the model · ${total}` };
  }
  return {
    working: false,
    quiet: true,
    text:
      `Nothing has arrived for ${span(quiet)} · ${total} in all. The model may be busy or ` +
      `overloaded. Stop ends the wait and keeps what has arrived; Sovatela also gives up ` +
      `by itself if the silence goes on for several minutes.`,
  };
}

/**
 * Whether a reply is thinking and has shown nothing of its answer yet: the
 * one time "Answer now" means anything. GLM-5.3 thinks in a separate field,
 * which the backend reports as the "🤔 Thinking…" step; a model that thinks
 * in `<think>` markup shows it in the text.
 */
export function isThinking(m) {
  if (hasVisibleText(m.text || "")) return false;
  return (m.status || "").startsWith("🤔") || (m.text || "").includes("<think>");
}

/** Said once to a screen reader after TELL_AFTER of silence. */
export function quietAnnouncement(quiet) {
  return `Still waiting: nothing has arrived from the model for ${span(quiet)}.`;
}
