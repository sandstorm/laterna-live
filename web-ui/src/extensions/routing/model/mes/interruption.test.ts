import { describe, expect, it } from "vitest";
import { changeOutput, withFrameRate } from "../plan/plan.ts";
import { appliedPlan } from "../plan/windows.ts";
import { liveMe, testOutputs } from "../test-outputs.ts";
import { frameRateInterruption, mesInterruption } from "./interruption.ts";
import { currentMes, newMe } from "./me-edits.ts";
import { onAirMes } from "./on-air.ts";

const info = testOutputs();
const applied = changeOutput(appliedPlan(info), "window:STAGE", { display: 1 });
const situation = { info, applied, onAir: ["STAGE", "LED"] };
const mes = currentMes(info);

describe("another frame rate", () => {
  it("names what restarts, what switches and what stays", () => {
    const asked = frameRateInterruption(situation, withFrameRate(applied, 25, info));
    expect(asked.question).toBe("Change the show from 50 to 25 fps?");
    expect(asked.effects).toEqual([
      "STAGE: 25 fps from then on, without a restart.",
      "STAGE: the DeckLink outputs restart in the new mode, black for about a second.",
      "Beamer: a fullscreen display switches to a mode for 25 fps if it has one, black for a moment.",
      "LED: not touched (a frame rate of its own).",
    ]);
    expect(asked.onAir).toEqual(["STAGE"]);
  });

  it("says when an ME stays at its card's rate", () => {
    const { effects } = frameRateInterruption(situation, withFrameRate(applied, 60, info));
    expect(effects[0]).toMatch(/^Beamer/);
    expect(effects[1]).toBe("STAGE: still at the rate of the DeckLink card.");
  });
});

describe("other MEs", () => {
  it("restarts the changed one only", () => {
    const asked = mesInterruption(situation, mes, [{ ...mes[0], name: "MAIN", dsks: 3 }, mes[1]])!;
    expect(asked.question).toBe("Restart STAGE with the new settings?");
    expect(asked.effects).toEqual([
      "STAGE: STAGE → MAIN, 2 DSKs → 3 DSKs.",
      "STAGE stops and starts again: black for a moment on HDMI STAGE, DeckLink 1. Program and preview come back, its DSKs start off.",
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
