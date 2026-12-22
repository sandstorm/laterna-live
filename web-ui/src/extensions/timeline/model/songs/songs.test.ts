import { expect, test } from "vitest";
import type { Song, SongFile, SoundRole, Timeline } from "../../../../generated/index.ts";
import type { Magnet } from "../dragging/magnet.ts";
import { applied, edits, takingBack } from "../tracks/edits.ts";
import { barNumber, barsOf, beatAt, beatsOf, nearestBeat, scaled, timeOfBeat, withTempo } from "./beats.ts";
import { outputsOf, toggled } from "./channel-outputs.ts";
import { draggedSong, songGrip, type SongPartHeld } from "./song-drag.ts";
import { findSong, isReady, newSong, splitSong, withChangedSong, withSong } from "./songs.ts";

const OFF: Magnet = { reach: 0, playhead: 0, seconds: false };
const FILE: SongFile = { file: "c.mp3", error: null, seconds: 60, channels: 2, looking: false, beat: { bpm: 128, first: 0.25 } };

function song(id: number, start: number, length: number, from = 0): Song {
  return { id, file: "a.mp3", start, from, length, grid: { bpm: 120, first: 0.5, pins: [] }, parts: [] };
}

/** Song 1 plays seconds 10..70 of its file at 0, song 2 follows after a gap. */
function show(): Timeline {
  return { version: 1, songs: [song(1, 0, 60, 10), song(2, 80, 40)], presets: {}, tracks: [{ target: { me: "LED" }, clips: [{ id: 1, start: 70, length: 5, scene: "g/a", fade: 0, fadeOut: 0 }] }] };
}

const spans = ({ songs }: Timeline) => songs.map(({ id, start, length, from }) => [id, start, length, from]);

/** Song `id` pressed at `at` and dragged to `to`; the show makes the same of the edits, and undo takes it back. */
function drag(id: number, part: SongPartHeld, [at, to]: [number, number], magnet = OFF) {
  const before = show();
  const dragged = draggedSong(before, songGrip(findSong(before, id)!, part, at, 100), to, magnet);
  const list = edits(before, dragged.timeline);
  expect(applied(before, list)).toEqual(dragged.timeline);
  expect(applied(dragged.timeline, takingBack(before, list))).toEqual(before);
  expect(applied(dragged.timeline, edits(dragged.timeline, before))).toEqual(before);
  return { spans: spans(dragged.timeline), line: dragged.line };
}

test("a song is moved; the one in its place gives way and is heard as before", () => {
  expect(drag(1, "body", [30, 35]).spans).toEqual([[1, 5, 60, 10], [2, 80, 40, 0]]);
  expect(drag(1, "body", [30, 60]).spans).toEqual([[1, 30, 60, 10], [2, 90, 30, 10]]);
  expect(drag(2, "body", [80, -9]).spans).toEqual([[2, 0, 40, 0], [1, 40, 20, 50]]);
  const inTheMiddle = drag(2, "body", [80, 10]).spans;
  expect(inTheMiddle.map(([, ...rest]) => rest)).toEqual([[0, 10, 10], [10, 40, 0], [50, 10, 60]]);
});

test("a song is trimmed within its file", () => {
  expect(drag(1, "end", [60, 75]).spans[0]).toEqual([1, 0, 75, 10]);
  expect(drag(2, "end", [120, 999]).spans[1]).toEqual([2, 80, 100, 0]);
  expect(drag(2, "start", [80, 90]).spans[1]).toEqual([2, 90, 30, 10]);
  expect(drag(2, "start", [80, 70]).spans[1], "there is nothing before the file").toEqual([2, 80, 40, 0]);
  expect(drag(1, "start", [0, 200]).spans[0][2]).toBeCloseTo(0.2);
});

test("clips, songs and beats attract", () => {
  expect(drag(2, "body", [80, 75.2], { ...OFF, reach: 0.5 })).toMatchObject({ line: 75 });
  expect(drag(2, "body", [80, 60.3], { ...OFF, reach: 0.5 })).toMatchObject({ line: 60 });
  const near = (time: number) => nearestBeat(song(1, 0, 60, 10), time);
  expect(drag(2, "end", [120, 30.6 + 60], { ...OFF, reach: 0.5, beat: near }), "its own beats do not").toMatchObject({ line: null });
});

test("a sound file becomes a song with the beat found in it", () => {
  const timeline = withSong(show(), newSong(9, FILE, 110));
  expect(findSong(timeline, 9)).toEqual({ id: 9, file: "c.mp3", start: 110, from: 0, length: 60, grid: { bpm: 128, first: 0.25, pins: [] }, parts: [] });
  expect(spans(timeline)[1]).toEqual([2, 80, 30, 0]);
  expect(newSong(9, { ...FILE, beat: null }, -3)).toMatchObject({ start: 0, grid: { bpm: 120, first: 0 } });
  expect([isReady(FILE), isReady({ ...FILE, looking: true }), isReady({ ...FILE, seconds: null })]).toEqual([true, false, false]);
});

test("a song in two plays on as one", () => {
  const { songs } = splitSong(show(), 1, 20);
  expect(songs.map(({ start, length, from }) => [start, length, from])).toEqual([[0, 20, 10], [20, 40, 30], [80, 40, 0]]);
  expect(new Set(songs.map(({ id }) => id)).size).toBe(3);
  expect(spans(splitSong(show(), 1, 70))).toEqual(spans(show()));
});

test("correcting the beat is one edit of that song", () => {
  const before = show();
  const after = withChangedSong(before, 2, (now) => ({ ...now, grid: withTempo(now.grid, 126.5) }));
  expect(edits(before, after)).toEqual([{ do: "putSong", song: { ...before.songs[1], grid: { bpm: 126.5, first: 0.5, pins: [] } } }]);
  expect([withTempo(before.songs[0].grid, 999).bpm, scaled(before.songs[0].grid, 2).bpm, scaled({ bpm: 200, first: 0, pins: [] }, 2).bpm]).toEqual([300, 240, 200]);
});

test("beats, also between pinned ones", () => {
  const grid = { bpm: 120, first: 0.5, pins: [{ beat: 4, at: 4.5 }] };
  expect([0, 0.5, 2.5, 4.5, 5.5].map((at) => beatAt(grid, at))).toEqual([-1, 0, 2, 4, 6]);
  expect([-1, 0, 2, 4, 6].map((beat) => timeOfBeat(grid, beat))).toEqual([0, 0.5, 2.5, 4.5, 5.5]);
  expect(nearestBeat(song(1, 100, 60, 10), 100.3)).toBeCloseTo(100.5);
  expect(barsOf(song(1, 100, 8, 10), 0)).toEqual([0.5, 2.5, 4.5, 6.5]);
  expect(barsOf(song(1, 100, 8, 10), 3)).toEqual([2.5, 6.5]);
  expect(barsOf(song(1, 100, 8, 10), 0).map((at) => barNumber(song(1, 100, 8, 10), at))).toEqual([6, 7, 8, 9]);
  expect(beatsOf(song(1, 100, 2, 10), 0.4)).toEqual([0, 0.5, 1, 1.5]);
  expect(beatsOf(song(1, 100, 2, 10), 0.6)).toEqual([]);
});

test("where channels are heard", () => {
  const output = (id: number, role: SoundRole = "pa") => ({ id, name: `${id}`, device: "", channel: id, level: 0, role });
  const settings = { outputs: [output(1), output(2), output(7)], delay: 0 };
  expect([1, 2, 4].map((channels) => outputsOf(settings, channels))).toEqual([[[1, 2]], [[1], [2]], [[1], [2], [7], []]]);
  expect(outputsOf(settings, 3, [[7], [1, 9]])).toEqual([[7], [1], []]);
  const monitored = { outputs: [output(3, "monitor"), output(1), output(2)], delay: 0 };
  expect(outputsOf(monitored, 2)).toEqual([[1], [2]]);
  expect(outputsOf(monitored, 1, [[3, 1]])).toEqual([[1]]);
  expect(toggled([[1], [2]], 1, 2)).toEqual([[1], []]);
  expect(toggled([[1], [2]], 0, 7)).toEqual([[1, 7], [2]]);
});
