import { describe, expect, it } from "vitest";
import {
  beatState,
  clock,
  isThinking,
  quietAnnouncement,
  QUIET_AFTER,
  WORKING_WITHIN,
} from "../src/lib/beat.js";

const s = 1000;

describe("the heartbeat under a reply", () => {
  it("shows the time since the message was sent", () => {
    expect(clock(0)).toBe("0:00");
    expect(clock(7 * s)).toBe("0:07");
    expect(clock(102 * s)).toBe("1:42");
    expect(clock(725 * s)).toBe("12:05");
    expect(clock(3723 * s)).toBe("1:02:03");
  });

  it("pulses while anything arrives, thinking included", () => {
    const beat = { started: 0, last: 100 * s, stream: true };
    const now = 100 * s + WORKING_WITHIN - 1;
    expect(beatState(beat, now)).toMatchObject({ working: true, quiet: false });
    expect(beatState(beat, now).text).toBe("The model is working · 1:43");
  });

  it("stops pulsing when nothing arrives, and says so in words after a while", () => {
    const beat = { started: 0, last: 10 * s, stream: true };
    const waiting = beatState(beat, 10 * s + WORKING_WITHIN);
    expect(waiting).toMatchObject({ working: false, quiet: false });
    expect(waiting.text).toMatch(/^Waiting for the model/);

    const quiet = beatState(beat, 10 * s + QUIET_AFTER + 15 * s);
    expect(quiet).toMatchObject({ working: false, quiet: true });
    expect(quiet.text).toMatch(/^Nothing has arrived for 45 s · 0:55 in all\./);
    // What can be done, and that nothing is lost by doing it.
    expect(quiet.text).toMatch(/Stop ends the wait and keeps what has arrived/);
    // Words for this computer too: no provider is named.
    expect(quiet.text).not.toMatch(/Scaleway/);
  });

  it("counts a request that was never taken as silence from the start", () => {
    const beat = { started: 0, last: 0, stream: true };
    expect(beatState(beat, QUIET_AFTER).quiet).toBe(true);
  });

  it("never calls a picture quiet: it is one request that answers once", () => {
    const beat = { started: 0, last: 0, stream: false };
    const later = beatState(beat, 10 * 60 * s);
    expect(later).toMatchObject({ working: true, quiet: false, text: "Working · 10:00" });
  });

  it("offers Answer now only while the model is thinking and nothing shows", () => {
    expect(isThinking({ text: "", status: "🤔 Thinking…" })).toBe(true);
    expect(isThinking({ text: "<think>recalling cities", status: "" })).toBe(true);
    // The answer is coming: too late to stop the thinking.
    expect(isThinking({ text: "<think>x</think>Paris is", status: "" })).toBe(false);
    // Asked again after a stop, or searching: not thinking.
    expect(isThinking({ text: "", status: "💭 Thinking stopped — asking the model to answer straight away…" })).toBe(false);
    expect(isThinking({ text: "", status: "🔎 Searching the web…" })).toBe(false);
  });

  it("tells a screen reader the length of the silence in minutes", () => {
    expect(quietAnnouncement(60 * s)).toBe(
      "Still waiting: nothing has arrived from the model for 1 min.",
    );
    expect(quietAnnouncement(130 * s)).toMatch(/for 2 min 10 s\.$/);
  });
});
