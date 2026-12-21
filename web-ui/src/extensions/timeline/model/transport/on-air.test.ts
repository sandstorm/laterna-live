import { expect, it } from "vitest";
import type { TimelineState, UiState } from "../../../../generated/index.ts";
import { testMe, testState } from "../../../../testing/testing.ts";
import { transportInterruption } from "./on-air.ts";

const timeline = (scene: string, more: Partial<TimelineState> = {}): TimelineState => ({
  scene, revision: 1, refused: 0, playing: true, fadingOut: false, position: 10, onAir: false, locked: false, error: null, hasSongs: true, ...more,
});

function stateWith(...timelines: TimelineState[]): UiState {
  const state = testState();
  return { ...state, timelines, live: { ...state.live, mes: [testMe("STAGE", { program: { scene: "g/s0" } as never }), testMe("LED", { program: { scene: "g/s0" } as never })] } };
}

it("a locked timeline on air asks before it stops or jumps; unlocked or off air it does not", () => {
  const onAir = stateWith(timeline("g/s0", { onAir: true, locked: true }));
  expect(transportInterruption(onAir, "g/s0", { do: "seek", at: 65 })).toMatchObject({ question: "Move s0 on air?", effects: ["s0 jumps to 1:05.0 on STAGE and LED."], onAir: ["STAGE", "LED"] });
  expect(transportInterruption(onAir, "g/s0", { do: "stop" })).toMatchObject({ confirm: "stop" });
  expect(transportInterruption(stateWith(timeline("g/s0", { onAir: true })), "g/s0", { do: "seek", at: 0 })).toBeNull();
  expect(transportInterruption(stateWith(timeline("g/s0", { locked: true })), "g/s0", { do: "stop" })).toBeNull();
});

it("one with songs that plays asks when another on air would fade out", () => {
  const onAir = timeline("g/s0", { onAir: true, locked: true });
  const next = timeline("g/s1", { playing: false });
  expect(transportInterruption(stateWith(onAir, next), "g/s1", { do: "play" })).toMatchObject({ question: "Play s1 and fade out s0?", onAir: ["STAGE", "LED"], confirm: "play" });
  expect(transportInterruption(stateWith(onAir, { ...next, hasSongs: false }), "g/s1", { do: "play" }), "without songs").toBeNull();
  expect(transportInterruption(stateWith({ ...onAir, hasSongs: false }, next), "g/s1", { do: "play" }), "the one on air without songs").toBeNull();
  expect(transportInterruption(stateWith({ ...onAir, fadingOut: true }, next), "g/s1", { do: "play" }), "fading out already").toBeNull();
});
