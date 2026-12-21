import { describe, expect, it } from "vitest";
import type { Route } from "../../../../generated/index.ts";
import shared from "../../../../../../player/crates/laterna-core/src/show/restart-cases.json";
import { sameJson } from "../../../../core/json/json.ts";
import { MULTIVIEW, asShown } from "../outputs/output.ts";
import { fullScreenOn, testOutputs, windowRoute } from "../test-outputs.ts";
import { appliedPlan } from "./applied.ts";
import { newMe } from "../mes/me-edits.ts";
import { livePart, startsAlone } from "./drastic.ts";
import { addMe, changeMe, findMe, removeMe } from "./mes.ts";
import { addOutput, changeOutput, findOutput, removeOutput, type Plan } from "./plan.ts";
import { addSurface, changeSurface, putOnSurface } from "./surfaces.ts";

const CARD = "decklink:1";
const plan = fullScreenOn(appliedPlan(testOutputs()), 1, 0);
const waits = (wanted: Plan, applied = plan) => expect(livePart(applied, wanted));

// (the same cases as laterna-core's show/restart.rs: those in restart-cases.json for both, and these)
describe("the cases shared with laterna-core", () => {
  const applied = appliedPlan(testOutputs({ routes: shared.now as Route[] }));
  for (const { name, drastic, then } of shared.cases) {
    it(name, () => {
      const wanted = { ...applied, routes: (then as Route[]).map(asShown) };
      expect(sameJson(livePart(applied, wanted), wanted)).toBe(!drastic);
    });
  }
});

describe("waits for Apply", () => {
  it("another frame rate", () => {
    waits({ ...plan, frameRate: 25 }).toEqual(plan);
  });

  it("a DeckLink connector used, no longer used, off, in another mode, or sent to from another ME or the multiview", () => {
    waits(changeOutput(plan, CARD, { decklink: "1:1080p25:fillkey" })).toEqual(plan);
    waits(changeOutput(plan, CARD, { open: false })).toEqual(plan);
    waits(addOutput(plan, { decklink: "2:1080p50:fill", ...MULTIVIEW })).toEqual(plan);
    expect(findOutput(livePart(plan, removeOutput(plan, CARD)), CARD)).toEqual(findOutput(plan, CARD));
    waits(changeOutput(plan, CARD, { me: "LED" })).toEqual(plan);
    waits(changeOutput(plan, CARD, MULTIVIEW)).toEqual(plan);
  });

  it("a surface with a DeckLink output on it that goes to another ME, with all its outputs", () => {
    const wall = putOnSurface(putOnSurface(addSurface(plan, { id: 1, name: "Wall", me: "STAGE", feed: "program" }), CARD, 1), "window:1", 1);
    waits(changeSurface(wall, 1, { me: "LED" }), wall).toEqual(wall);
    const renamed = changeSurface(wall, 1, { me: "LED", name: "Floor" });
    expect(livePart(wall, renamed)).toEqual(changeSurface(wall, 1, { name: "Floor" }));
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

  it("name, feed, FTB of a card", () => {
    live(changeOutput(plan, CARD, { name: "Keyer", feed: "clean", ftb: false }));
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

describe("the MEs wait for Apply", () => {
  const LED = "syphon:Laterna";
  const led = findMe(plan, "LED")!;
  const section = { x: 384, y: 128, width: 768, height: 256, angle: 0 };

  it("with their names, sizes, and all outputs of one that goes", () => {
    waits(changeMe(plan, "LED", { ...led, name: "WALL", width: 1024, dsks: 1 })).toEqual(plan);
    waits(removeMe(plan, "STAGE")).toEqual(plan);
  });

  it("a new one with its outputs: a new output waits, one that was there stays where it is", () => {
    const more = addMe(plan, newMe(plan.mes));
    waits(addOutput(more, windowRoute(2, { me: "ME 3" }))).toEqual(plan);
    waits(changeOutput(more, LED, { me: "ME 3", feed: "program" })).toEqual(plan);
  });

  it("the sections on another size, not those on the same", () => {
    const onWall = putOnSurface(addSurface(plan, { id: 1, name: "Wall", me: "LED", feed: "clean" }), LED, 1);
    const placed = changeOutput(onWall, LED, { section });
    expect(livePart(onWall, placed)).toEqual(placed);
    waits(changeOutput(changeMe(onWall, "LED", { ...led, width: 1536 }), LED, { section }), onWall).toEqual(onWall);
    const renamed = changeMe(placed, "LED", { ...led, name: "WALL" });
    expect(livePart(onWall, renamed), "the size stays: live, on the name it has now").toEqual(placed);
    const back = changeOutput(changeMe(placed, "LED", { ...led, width: 1536 }), LED, { section: undefined });
    waits(back, placed).toEqual(placed);
  });

  it("surfaces never: a new one, another feed or name is live; one on a new ME waits with it", () => {
    const wall = addSurface(plan, { id: 1, name: "Wall", me: "LED", feed: "clean" });
    expect(livePart(plan, wall)).toEqual(wall);
    const onWall = putOnSurface(wall, LED, 1);
    const other = changeSurface(onWall, 1, { name: "Floor", me: "STAGE", feed: "program" });
    expect(livePart(onWall, other)).toEqual(other);
    const more = addMe(onWall, newMe(plan.mes));
    waits(changeSurface(more, 1, { me: "ME 3" }), onWall).toEqual(onWall);
    waits(addSurface(more, { id: 2, name: "New", me: "ME 3", feed: "program" }), onWall).toEqual(onWall);
  });
});

describe("applied, starts again", () => {
  const led = findMe(plan, "LED")!;
  const wall = changeMe(plan, "LED", { ...led, name: "WALL", width: 1024 });

  it("the one ME whose settings wait, whatever goes on beside it", () => {
    expect(startsAlone(plan, wall)).toBe("LED");
    expect(startsAlone(plan, changeOutput(wall, "window:1", { name: "Beamer" }))).toBe("LED");
    const onLed = changeOutput(plan, CARD, { me: "LED" });
    expect(startsAlone(onLed, changeMe(onLed, "LED", { ...led, name: "WALL" })), "its card goes with its name").toBe("LED");
  });

  it("the show for all else", () => {
    const both = changeMe(wall, "STAGE", { ...findMe(plan, "STAGE")!, dsks: 4 });
    const moved = changeOutput(wall, CARD, { me: "WALL" });
    for (const wanted of [both, addMe(wall, newMe(plan.mes)), removeMe(plan, "LED"), { ...wall, frameRate: 25 }, changeOutput(wall, CARD, { open: false }), fullScreenOn(wall, 1, 1), moved]) {
      expect(startsAlone(plan, wanted)).toBeNull();
    }
  });
});
