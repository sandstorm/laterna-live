import { describe, expect, it } from "vitest";
import { appliedPlan } from "../plan/applied.ts";
import { changeOutput, removeOutput, withFrameRate } from "../plan/plan.ts";
import { fullScreenOn, liveMe, testOutputs } from "../test-outputs.ts";
import { applyInterruption, mesInterruption, offAirInterruption } from "./interruption.ts";
import { currentMes, newMe } from "./me-edits.ts";
import { onAirMes } from "./on-air.ts";

const info = testOutputs();
const applied = fullScreenOn(appliedPlan(info), 1, 1);
const situation = { info, applied, onAir: ["STAGE", "LED"] };
const mes = currentMes(info);

describe("what waits, applied", () => {
  it("says what changes and that everything is black", () => {
    const asked = applyInterruption(situation, withFrameRate(applied, 25, info));
    expect(asked.question).toBe("Apply this and start the show again?");
    expect(asked.effects.slice(0, 2)).toEqual(["show: 50 → 25 fps.", "DeckLink 1: 1080p50 fillkey → 1080p25 fillkey."]);
    expect(asked.effects[2]).toMatch(/every output of every ME is black/);
    expect(asked.onAir).toEqual(["STAGE", "LED"]);
  });

  it("without a show.json it is applied while the show runs", () => {
    const asked = applyInterruption({ ...situation, info: testOutputs({ saves: false }) }, withFrameRate(applied, 25, info));
    expect(asked.confirm).toBe("apply");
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

  it("not for an ME that is not on air, for another name, or for what waits for Apply", () => {
    expect(offAirInterruption({ ...situation, onAir: ["LED"] }, removeOutput(applied, WINDOW))).toBeNull();
    expect(offAirInterruption(situation, changeOutput(applied, WINDOW, { name: "Beamer" }))).toBeNull();
    expect(offAirInterruption(situation, removeOutput(applied, "decklink:1"))).toBeNull();
  });
});

describe("other MEs", () => {
  it("restarts the changed one only", () => {
    const asked = mesInterruption(situation, mes, [{ ...mes[0], name: "MAIN", dsks: 3 }, mes[1]])!;
    expect(asked.question).toBe("Restart STAGE with the new settings?");
    expect(asked.effects).toEqual([
      "STAGE: STAGE → MAIN, 2 DSKs → 3 DSKs.",
      "STAGE stops and starts again: black for a moment on Window 1, DeckLink 1. Program and preview come back, its DSKs start off.",
      "LED: not touched.",
    ]);
    expect(asked.onAir).toEqual(["STAGE"]);
  });

  it("asks nothing when nothing changes", () => {
    expect(mesInterruption(situation, mes, [...mes])).toBeNull();
  });

  it("restarts everything with another number of them", () => {
    expect(mesInterruption(situation, mes, [...mes, newMe(mes)])!.question).toBe("Add ME 3 and restart the switcher?");
    const removed = mesInterruption(situation, mes, [mes[0]])!;
    expect(removed.question).toBe("Remove LED and restart the switcher?");
    expect(removed.effects[0]).toBe("Goes with LED: Syphon “Laterna”.");
    expect(removed.onAir).toEqual(["STAGE", "LED"]);
  });
});

it("is on air with a picture, an output that is on, and no fade to black", () => {
  const black = { level: 1, on: true, rate: 1 };
  expect(onAirMes([liveMe("STAGE"), liveMe("LED", { program: null })], applied)).toEqual(["STAGE"]);
  expect(onAirMes([liveMe("STAGE", { fadeToBlack: black } as object), liveMe("OTHER")], applied)).toEqual([]);
});
