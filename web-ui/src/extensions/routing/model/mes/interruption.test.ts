import { describe, expect, it } from "vitest";
import { appliedPlan } from "../plan/applied.ts";
import { changeMe, findMe, removeMe } from "../plan/mes.ts";
import { changeOutput, removeOutput, withFrameRate } from "../plan/plan.ts";
import { fullScreenOn, liveMe, testOutputs } from "../test-outputs.ts";
import { applyInterruption, offAirInterruption } from "./interruption.ts";
import { meError, newMe } from "./me-edits.ts";
import { onAirMes } from "./on-air.ts";

const info = testOutputs();
const applied = fullScreenOn(appliedPlan(info), 1, 1);
const situation = { info, applied, onAir: ["STAGE", "LED"] };
const stage = findMe(applied, "STAGE")!;

describe("what waits, applied", () => {
  it("says what changes and that everything is black", () => {
    const asked = applyInterruption(situation, withFrameRate(applied, 25, info), "show")!;
    expect(asked.question).toBe("Apply this and start the show again?");
    expect(asked.effects.slice(0, 2)).toEqual(["show: 50 → 25 fps.", "DeckLink 1: 1080p50 fillkey → 1080p25 fillkey."]);
    expect(asked.effects[2]).toMatch(/every output of every ME is black/);
    expect(asked.onAir).toEqual(["STAGE", "LED"]);
  });

  it("without a show.json it is applied while the show runs", () => {
    const asked = applyInterruption({ ...situation, info: testOutputs({ saves: false }) }, withFrameRate(applied, 25, info), "show")!;
    expect(asked.confirm).toBe("apply");
  });

  it("that nothing starts again for any more, asks only for what it takes off air", () => {
    expect(applyInterruption(situation, changeOutput(applied, "window:1", { name: "Beamer" }), undefined)).toBeNull();
    expect(applyInterruption(situation, removeOutput(applied, "window:1"), undefined)!.question).toBe("Take Window 1 off air?");
  });
});

describe("outputs taken off air at once", () => {
  const WINDOW = "window:1";

  it("asks for one that is removed, off or no longer full screen", () => {
    const asked = offAirInterruption(situation, removeOutput(applied, WINDOW))!;
    expect(asked).toMatchObject({ question: "Take Window 1 off air?", effects: ["Window 1 (full screen on Beamer) no longer shows STAGE PROGRAM."], onAir: ["STAGE"] });
    expect(offAirInterruption(situation, changeOutput(applied, WINDOW, { open: false }))).not.toBeNull();
    expect(offAirInterruption(situation, changeOutput(applied, WINDOW, { window: { id: 1, fullScreen: false, keepAfloat: false } }))).not.toBeNull();
  });

  it("not for an ME that is not on air, or for another name", () => {
    expect(offAirInterruption({ ...situation, onAir: ["LED"] }, removeOutput(applied, WINDOW))).toBeNull();
    expect(offAirInterruption(situation, changeOutput(applied, WINDOW, { name: "Beamer" }))).toBeNull();
  });
});

describe("other MEs, applied", () => {
  it("restarts the only changed one, not the others", () => {
    const asked = applyInterruption(situation, changeMe(applied, "STAGE", { ...stage, name: "MAIN", dsks: 3 }), { me: 0 })!;
    expect(asked.question).toBe("Restart STAGE with the new settings?");
    expect(asked.effects).toEqual([
      "STAGE: STAGE → MAIN, 2 DSKs → 3 DSKs.",
      "STAGE stops and starts again: black for a moment on Window 1, DeckLink 1. Program and preview come back, its DSKs start off.",
      "LED: not touched.",
    ]);
    expect([asked.onAir, asked.confirm]).toEqual([["STAGE"], "restart STAGE"]);
  });

  it("restarts the show with another number of them", () => {
    const asked = applyInterruption(situation, removeMe(applied, "LED"), "show")!;
    expect(asked.question).toBe("Apply this and start the show again?");
    expect(asked.effects.slice(0, 2)).toEqual(["LED: removed.", "Syphon “Laterna”: removed (stops sending)."]);
    expect(asked.onAir).toEqual(["STAGE", "LED"]);
  });
});

it("says why the show would not take an ME", () => {
  const more = newMe(applied.mes);
  expect(meError(more, applied.mes)).toBeNull();
  const wrong = [{ name: "LED" }, { name: "" }, { name: "*" }, { width: 9 }, { height: 1080.5 }, { height: null }, { dsks: 9 }, { frameRate: 0 }].map((part) => meError({ ...more, ...part }, applied.mes));
  expect(wrong.map((error) => error?.match(/two MEs|name|width|height|DSKs|frame rate/)?.[0])).toEqual(["two MEs", "name", "name", "width", "height", "height", "DSKs", "frame rate"]);
  expect(meError(more, Array(8).fill(stage))).toBe("at most 8 MEs");
});

it("is on air with a picture, an output that is on, and no fade to black", () => {
  const black = { level: 1, on: true, rate: 1 };
  expect(onAirMes([liveMe("STAGE"), liveMe("LED", { program: null })], applied)).toEqual(["STAGE"]);
  expect(onAirMes([liveMe("STAGE", { fadeToBlack: black } as object), liveMe("OTHER")], applied)).toEqual([]);
});
