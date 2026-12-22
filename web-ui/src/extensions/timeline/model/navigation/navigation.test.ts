import { expect, test } from "vitest";
import { beatsAround, stepThrough, stopOnTheWay } from "./marks.ts";
import { SCENE_SECONDS, SourceTape } from "./source-tape.ts";

test("the wheel steps from mark to mark, and stays at the last one", () => {
  const marks = [0, 2, 4, 4, 7];
  expect(stepThrough(marks, 1, 1)).toBe(2);
  expect(stepThrough(marks, 2, 2)).toBe(7);
  expect(stepThrough(marks, 2, 9)).toBe(7);
  expect(stepThrough(marks, 4.5, -1)).toBe(4);
  expect(stepThrough(marks, 0, -1)).toBe(0);
});

test("a song's beats and bars around the playhead, only inside the song", () => {
  const song = { id: 1, file: "a.mp3", start: 10, from: 0, length: 8, grid: { bpm: 120, first: 0, pins: [] }, parts: [] };
  expect(beatsAround(song, 11.2, 1, 1)).toEqual([10, 10.5, 11, 11.5, 12]);
  expect(beatsAround(song, 13, 4, 1)).toEqual([10, 12, 14, 16]);
  expect(beatsAround(song, 10.1, 1, 1)).toEqual([10, 10.5, 11]);
});

test("a slow turn stops at the first edit it passes, either way", () => {
  expect(stopOnTheWay([4, 8], 3.9, 0.2)).toBe(4);
  expect(stopOnTheWay([4, 8], 4, 0.2), "not where it stands").toBeNull();
  expect(stopOnTheWay([4, 8], 8.1, -0.2)).toBe(8);
  expect(stopOnTheWay([4, 8], 5, 1)).toBeNull();
});

test("the source tape: every scene 8 s; the clip from In to Out, else the scene's stretch", () => {
  const tape = new SourceTape(["g/a", "g/b", "g/c"]);
  expect([tape.length, tape.sceneAt(9), tape.startOf("g/c"), tape.clamp(99) < 24, tape.starts]).toEqual([24, "g/b", 16, true, [0, 8, 16]]);
  expect(tape.clip({ at: 9, in: null, out: null })).toEqual({ scene: "g/b", length: SCENE_SECONDS });
  expect(tape.clip({ at: 20, in: 10, out: 13 })).toEqual({ scene: "g/b", length: 3 });
  expect(tape.clip({ at: 20, in: 10, out: null })).toEqual({ scene: "g/b", length: 6 });
  expect(tape.clip({ at: 2, in: null, out: 16 })).toEqual({ scene: "g/b", length: 8 });
  expect(tape.clip({ at: 2, in: null, out: 19 })).toEqual({ scene: "g/c", length: 3 });
  expect(new SourceTape([]).clip({ at: 0, in: null, out: null })).toBeNull();
});
