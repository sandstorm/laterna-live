import { describe, expect, it } from "vitest";
import { MULTIVIEW, outputKey } from "../outputs/output.ts";
import { testOutputs } from "../test-outputs.ts";
import { changesOf } from "./changes.ts";
import { addOutput, changeOutput, findOutput, freeDisplays, removeOutput, sourceWithoutWindow, whyNot, withFrameRate } from "./plan.ts";
import { appliedPlan, followWindows } from "./windows.ts";

const info = testOutputs();
const plan = appliedPlan(info);
const STAGE = "window:STAGE";
const CARD = "decklink:1";

describe("changes in words", () => {
  const words = (next: typeof plan) => changesOf(plan, next, info);

  it("says nothing without a change, also after a name was given and taken again", () => {
    const named = changeOutput(plan, STAGE, { name: "Beamer" });
    expect(words(named)).toEqual(["Floating window STAGE: called “Beamer”"]);
    expect(words(changeOutput(named, STAGE, { name: undefined }))).toEqual([]);
  });

  it("says where a window goes", () => {
    expect(words(changeOutput(plan, STAGE, { display: 1 }))).toEqual(["HDMI STAGE: STAGE PROGRAM in a floating window → STAGE PROGRAM on Beamer"]);
  });

  it("says that an ME's DeckLink outputs restart", () => {
    expect(words(removeOutput(plan, CARD))).toEqual(["DeckLink 1: removed (stops sending)", "the DeckLink outputs of STAGE restart: black for about a second"]);
  });
});

describe("the multiview", () => {
  it("goes to a window, not to DeckLink or Syphon", () => {
    expect(whyNot(plan, findOutput(plan, CARD)!, MULTIVIEW)).toMatch(/not to DeckLink/);
    expect(whyNot(plan, findOutput(plan, STAGE)!, MULTIVIEW)).toBeNull();
    const both = addOutput(plan, { window: true, ...MULTIVIEW, display: null, open: true });
    expect(whyNot(both, findOutput(plan, STAGE)!, MULTIVIEW)).toMatch(/already/);
  });

  it("is what a new window shows once every ME has one", () => {
    expect(sourceWithoutWindow(plan, info)).toEqual({ me: "LED", feed: "program" });
    const full = addOutput(plan, { window: true, me: "LED", feed: "program" });
    expect(sourceWithoutWindow(full, info)).toEqual(MULTIVIEW);
    expect(sourceWithoutWindow(addOutput(full, { window: true, ...MULTIVIEW }), info)).toBeUndefined();
  });
});

it("offers the displays no other open window has", () => {
  const onWall = changeOutput(plan, STAGE, { display: 0 });
  expect([freeDisplays(onWall, info), freeDisplays(onWall, info, STAGE), freeDisplays(changeOutput(onWall, STAGE, { open: false }), info)]).toEqual([[1], [0, 1], [0, 1]]);
});

it("takes DeckLink outputs along to another frame rate where the card has the mode", () => {
  expect(findOutput(withFrameRate(plan, 25, info), CARD)!.decklink).toBe("1:1080p25:fillkey");
  expect(findOutput(withFrameRate(plan, 60, info), CARD)!.decklink).toBe("1:1080p50:fillkey");
});

describe("windows at the computer", () => {
  const windows = (more: object) => testOutputs({ windows: { ...info.windows, ...more } });

  it("come into the routing, the multiview's too", () => {
    const now = windows({ LED: { open: true, has: true, display: 1 }, "": { open: true, has: true, display: 0 } });
    const { applied, draft } = followWindows(plan, plan, now);
    expect(applied.routes.slice(3).map(outputKey)).toEqual(["window:LED", "multiview"]);
    expect(draft.routes).toEqual(applied.routes);
    expect(appliedPlan(now).routes.at(-1)).toMatchObject({ multiview: true, me: "", display: 0, open: true });
  });

  it("closed: off in both, but an edit of the draft stays; nothing new: the same plans", () => {
    const closed = windows({ STAGE: { open: false, has: true, display: null } });
    const followed = followWindows(plan, plan, closed);
    expect([findOutput(followed.applied, STAGE)!.open, findOutput(followed.draft, STAGE)!.open]).toEqual([false, false]);
    expect(followWindows(plan, plan, info)).toEqual({ applied: plan, draft: plan });
    expect(followWindows(plan, plan, info).applied).toBe(plan);
  });
});
