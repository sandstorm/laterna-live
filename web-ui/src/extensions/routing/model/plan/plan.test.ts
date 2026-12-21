import { describe, expect, it } from "vitest";
import { MULTIVIEW, outputKey } from "../outputs/output.ts";
import { fullScreenOn, testOutputs, windowRoute } from "../test-outputs.ts";
import { appliedPlan, followShow } from "./applied.ts";
import { changesOf } from "./changes.ts";
import { newMe } from "../mes/me-edits.ts";
import { addMe, changeMe, findMe, removeMe } from "./mes.ts";
import { addOutput, changeOutput, findOutput, freeDisplays, freeWindowId, removeOutput, sourceOfNewWindow, withFrameRate } from "./plan.ts";

const info = testOutputs();
const plan = appliedPlan(info);
const WINDOW = "window:1";
const CARD = "decklink:1";

describe("changes in words", () => {
  const words = (next: typeof plan) => changesOf(plan, next, info);

  it("says nothing without a change, also after a name was given and taken again", () => {
    const named = changeOutput(plan, WINDOW, { name: "Beamer" });
    expect(words(named)).toEqual(["Window 1: called “Beamer”"]);
    expect(words(changeOutput(named, WINDOW, { name: undefined }))).toEqual([]);
  });

  it("says where a window goes, and whether it stays above the others", () => {
    expect(words(fullScreenOn(plan, 1, 1))).toEqual(["Window 1: windowed on LED wall → full screen on Beamer"]);
    const afloat = { id: 1, fullScreen: false, keepAfloat: true };
    expect(words(changeOutput(plan, WINDOW, { window: afloat }))[0]).toMatch(/kept afloat$/);
  });

  it("says a card's other mode and other feed", () => {
    const change = { decklink: "1:1080p25:fillkey", ...MULTIVIEW };
    expect(words(changeOutput(plan, CARD, change))).toEqual(["DeckLink 1: STAGE DSKS → Multiview, 1080p50 fillkey → 1080p25 fillkey"]);
  });

  it("says an ME's other settings once, not at its outputs", () => {
    const wall = changeMe(plan, "LED", { ...findMe(plan, "LED")!, name: "WALL", width: 1024 });
    expect(words(wall)).toEqual(["LED: LED → WALL, 768×256 → 1024×256"]);
    expect(findOutput(wall, "syphon:Laterna")!.me).toBe("WALL");
    expect(words(removeMe(plan, "LED"))).toEqual(["LED: removed", "Syphon “Laterna”: removed (stops sending)"]);
    expect(words(addMe(plan, newMe(plan.mes)))).toEqual(["ME 3: new, 1920×1080"]);
  });
});

describe("a new window", () => {
  it("shows what no window shows yet", () => {
    expect(sourceOfNewWindow(plan)).toEqual({ me: "LED", feed: "program" });
    const withLed = addOutput(plan, windowRoute(2, { me: "LED" }));
    expect(sourceOfNewWindow(withLed)).toEqual(MULTIVIEW);
    expect(sourceOfNewWindow(addOutput(withLed, windowRoute(3, MULTIVIEW)))).toEqual({ me: "STAGE", feed: "program" });
  });

  it("has the first free number", () => {
    const two = addOutput(plan, windowRoute(3));
    const one = removeOutput(two, WINDOW);
    expect([freeWindowId([two]), freeWindowId([one]), freeWindowId([two, one])]).toEqual([2, 1, 2]);
  });
});

it("offers the displays no other window fills, before and after what waits", () => {
  const onWall = fullScreenOn(plan, 1, 0);
  expect([freeDisplays([plan], info), freeDisplays([onWall], info), freeDisplays([onWall], info, WINDOW)]).toEqual([[0, 1], [1], [0, 1]]);
  expect(freeDisplays([changeOutput(onWall, WINDOW, { open: false })], info)).toEqual([0, 1]);
  expect(freeDisplays([onWall, fullScreenOn(plan, 1, 1)], info)).toEqual([]);
});

it("takes DeckLink outputs along to another frame rate where the card has the mode", () => {
  expect(findOutput(withFrameRate(plan, 25, info), CARD)!.decklink).toBe("1:1080p25:fillkey");
  expect(findOutput(withFrameRate(plan, 60, info), CARD)!.decklink).toBe("1:1080p50:fillkey");
});

describe("the show changes by itself", () => {
  it("what is edited stays, the rest follows", () => {
    const edited = addOutput(removeOutput(changeOutput(plan, CARD, { decklink: "1:1080p25:fill" }), "syphon:Laterna"), windowRoute(7));
    const now = addOutput(changeOutput(changeOutput(plan, WINDOW, { open: false }), CARD, { name: "Keyer" }), windowRoute(2));
    const followed = followShow(edited, plan, now);
    expect(followed.routes.map(outputKey)).toEqual([WINDOW, CARD, "window:2", "window:7"]);
    expect([findOutput(followed, WINDOW)!.open, findOutput(followed, CARD)]).toMatchObject([false, { name: "Keyer", decklink: "1:1080p25:fill" }]);
  });

  it("what is edited of the MEs stays, and what comes for them follows their names", () => {
    const edited = removeMe(changeMe(plan, "LED", { ...findMe(plan, "LED")!, name: "WALL" }), "STAGE");
    const now = addOutput(addOutput(changeOutput(plan, "syphon:Laterna", { feed: "program" }), windowRoute(2, { me: "LED" })), windowRoute(3));
    const followed = followShow(edited, plan, now);
    expect(followed.mes).toEqual(edited.mes);
    expect(followed.routes.map((route) => [outputKey(route), route.me, route.feed])).toEqual([["syphon:Laterna", "WALL", "program"], ["window:2", "WALL", "program"]]);
  });

  it("an output removed elsewhere is gone, another frame rate is there, unless it is edited here", () => {
    const now = { ...removeOutput(plan, CARD), frameRate: 25 };
    expect(followShow(plan, plan, now)).toEqual(now);
    expect(followShow({ ...plan, frameRate: 60 }, plan, now).frameRate).toBe(60);
  });
});
