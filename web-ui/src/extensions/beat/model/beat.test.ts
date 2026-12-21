import { expect, test } from "vitest";
import type { BeatPage } from "../../../generated/index.ts";
import { BeatClock } from "./beat-clock.ts";
import { channelOptions, inputOptions, soundProblem, tempoInWords } from "./beat-words.ts";

const beat = (more: Partial<BeatPage> = {}): BeatPage => ({
  bpm: 120, fromSong: false, beat: 0, auto: true, confidence: 0.8, levels: [0, 0, 0, 0], devices: [{ name: "Mic", channels: 3 }], error: null, silent: false, loudness: null, input: "Mic",
  channels: "", autoLevel: false, level: 0, attack: 0.01, release: 0.25, ...more,
});

test("the dots go on with the tempo between two states, and are dark at the end of a beat", () => {
  const clock = new BeatClock();
  expect(clock.litBeat(0)).toBe(null);
  clock.tell({ beat: 3, bpm: 120 }, 1000);
  expect([1000, 1350, 1500, 2000].map((now) => clock.litBeat(now))).toEqual([3, null, 0, 1]);
  clock.tell({ beat: -0.9, bpm: 120 }, 0);
  expect(clock.litBeat(0)).toBe(3);
  clock.tell({ beat: 1, bpm: null }, 0);
  expect(clock.litBeat(0)).toBe(null);
});

test("what the tempo follows, in words", () => {
  expect(tempoInWords(beat())).toBe("follows the sound (80 % sure)");
  expect(tempoInWords(beat({ auto: false }))).toContain("set by hand");
  expect(tempoInWords(beat({ silent: true }))).toBe("no sound to follow");
  expect(tempoInWords(beat({ input: "", silent: true }))).toContain("choose a sound input");
  expect(tempoInWords(beat({ input: "@music" }))).toBe("from the music player's songs");
  expect(tempoInWords(beat({ bpm: null }))).toContain("listening");
});

test("the input and the channels that are set stay a choice", () => {
  expect(inputOptions(beat({ input: "Desk" })).at(-1)).toEqual(["Desk", "Desk (not there)"]);
  expect(inputOptions(beat({ input: "@music" })).map(([, label]) => label)).toEqual(["none", "Music player", "Mic"]);
  expect(channelOptions(beat()).map(([value]) => value)).toEqual(["", "1", "2", "3", "1-2"]);
  expect(channelOptions(beat({ channels: "3-4" })).at(-1)).toEqual(["3-4", "3-4"]);
});

test("a silent input says so, an error comes first", () => {
  expect(soundProblem(beat())).toBe("");
  expect(soundProblem(beat({ silent: true }))).toContain("“Mic” is silent");
  expect(soundProblem(beat({ silent: true, error: "gone" }))).toBe("gone");
});
