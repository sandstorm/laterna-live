import { describe, expect, it } from "vitest";
import { MULTIVIEW } from "../outputs/output.ts";
import { fullScreenOn, testOutputs, windowRoute } from "../test-outputs.ts";
import { appliedPlan } from "./applied.ts";
import { livePart } from "./drastic.ts";
import { addOutput, changeOutput, findOutput, removeOutput, type Plan } from "./plan.ts";

const CARD = "decklink:1";
const plan = fullScreenOn(appliedPlan(testOutputs()), 1, 0);
const waits = (wanted: Plan, applied = plan) => expect(livePart(applied, wanted));

// (the same cases as in laterna-core's show/restart.rs)
describe("waits for Apply", () => {
  it("another frame rate", () => {
    waits({ ...plan, frameRate: 25 }).toEqual(plan);
  });

  it("a DeckLink connector used, no longer used, off, or in another mode", () => {
    waits(changeOutput(plan, CARD, { decklink: "1:1080p25:fillkey" })).toEqual(plan);
    waits(changeOutput(plan, CARD, { open: false })).toEqual(plan);
    waits(addOutput(plan, { decklink: "2:1080p50:fill", ...MULTIVIEW })).toEqual(plan);
    expect(findOutput(livePart(plan, removeOutput(plan, CARD)), CARD)).toEqual(findOutput(plan, CARD));
  });

  it("a full screen window on another display", () => {
    waits(fullScreenOn(plan, 1, 1)).toEqual(plan);
  });

  it("but not what else is changed in the same output", () => {
    const named = changeOutput(plan, CARD, { decklink: "1:1080p25:fillkey", name: "Keyer", feed: "clean" });
    expect(findOutput(livePart(plan, named), CARD)).toMatchObject({ decklink: "1:1080p50:fillkey", name: "Keyer", feed: "clean", open: true });
  });
});

describe("is done while the show runs", () => {
  const live = (wanted: Plan, applied = plan) => expect(livePart(applied, wanted)).toEqual(wanted);

  it("name, feed, FTB, the multiview on a card", () => {
    live(changeOutput(plan, CARD, { name: "Keyer", me: "LED", feed: "clean", ftb: false }));
    live(changeOutput(plan, CARD, MULTIVIEW));
  });

  it("windows opened, closed, kept afloat, windowed somewhere else, full screen", () => {
    live(addOutput(plan, windowRoute(2)));
    live(removeOutput(plan, "window:1"));
    live(changeOutput(plan, "window:1", { window: { id: 1, display: 1, fullScreen: false, keepAfloat: true } }));
    const windowed = appliedPlan(testOutputs());
    live(fullScreenOn(windowed, 1, 1), windowed);
    const closed = changeOutput(plan, "window:1", { open: false });
    live(fullScreenOn(changeOutput(closed, "window:1", { open: true }), 1, 1), closed);
  });

  it("a connector set up but not used", () => {
    live(addOutput(plan, { decklink: "2:1080p50:fill", me: "LED", feed: "program", open: false }));
  });
});
