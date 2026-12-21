import { expect, test } from "vitest";
import type { Me, UiState } from "../../../generated/index.ts";
import { testMe, testState } from "../../../testing/testing.ts";
import { alarmLines, fadedToBlack, secondsToRetry, startNoteKey, wrongRate } from "./alarms.ts";

const NOT_BLACK = { level: 0, on: false, rate: 1 };

function stateWith(mes: Partial<Me>[], more: { beat?: object; setupOffAir?: boolean } = {}): UiState {
  const state = testState();
  const named = mes.map((me, i) => testMe(`ME${i + 1}`, { fadeToBlack: NOT_BLACK, frameRate: 50, ...me }));
  return { ...state, show: { ...state.show, setupOffAir: !!more.setupOffAir }, live: { ...state.live, mes: named, beat: { ...state.live.beat, ...more.beat } } };
}

test("nothing is wrong", () => {
  const state = stateWith([{}, {}]);
  expect([alarmLines(state), fadedToBlack(state), wrongRate(state), secondsToRetry(state)]).toEqual([[], null, null, null]);
});

test("a fade to black comes first, then the wizard, the MEs' problems, the sound", () => {
  const state = stateWith([{ error: "no GPU", warnings: ["late"] }, { fadeToBlack: { ...NOT_BLACK, level: 0.2 } }], { setupOffAir: true, beat: { input: "Mic", silent: true } });
  expect(alarmLines(state).map((line) => line.slice(0, 20))).toEqual(["ME2 is faded to blac", "the DeckLink wizard ", "ME1: stopped: no GPU", "ME1: late", "no sound from “Mic”"]);
  expect(fadedToBlack(state)).toBe(1);
});

test("of failed outputs the soonest try counts", () => {
  const down = [{ error: "gone" }] as unknown as Me["down"];
  expect(secondsToRetry(stateWith([{ down, retryIn: { after: 4 } }, { down, retryIn: { after: 2 } }, { retryIn: "now" }]))).toBe(2);
  expect(secondsToRetry(stateWith([{ down, retryIn: "now" }]))).toBe(0);
});

test("the rates of a display that does not fit", () => {
  expect(wrongRate(stateWith([{}, { frameRate: 59.94006, displayFit: { hz: 50.01, fit: "uneven" } }]))).toEqual({ me: 1, fps: 59.94, hz: 50 });
});

test("the note of the start before, until it was seen here", () => {
  const state = stateWith([{}]);
  const noted = { ...state, show: { ...state.show, startNote: "the show did not start with the new setup (no card); it is as before" } };
  expect(alarmLines(noted)).toEqual([noted.show.startNote]);
  expect(alarmLines(noted, true)).toEqual([]);
  expect(startNoteKey(noted)).not.toBe(startNoteKey({ ...noted, show: { ...noted.show, build: "another run" } }));
  expect(startNoteKey(state)).toBeNull();
});
