import { beforeEach, expect, test, vi } from "vitest";
import type { Timeline } from "../../../generated/index.ts";
import { Show } from "../../../core/show/show.ts";
import { testState } from "../../../testing/testing.ts";
import { withClip } from "../model/tracks/placing.ts";
import { Editor } from "./editor.ts";

const SCENE = "g/show";
const STAGE = { me: "STAGE" };

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
});

/** Three clips on STAGE with edits at 4 s and 8 s, the playhead at `position`; `songs`: under a song of 120 bpm. */
async function open(position: number, songs = false) {
  const song = { id: 1, file: "a.mp3", start: 0, from: 0, length: 60, grid: { bpm: 120, first: 0, pins: [] }, parts: [] };
  const clip = (id: number, start: number) => ({ id, start, length: 4, scene: "g/a", fade: 0, fadeOut: 0 });
  const timeline: Timeline = { version: 2, songs: songs ? [song] : [], presets: {}, tracks: [{ target: STAGE, clips: [clip(1, 0), clip(2, 4), clip(3, 8)] }] };
  const state = { scene: SCENE, revision: 1, refused: 0, playing: false, fadingOut: false, position, onAir: false, locked: false, error: null, hasSongs: false };
  const show = new Show({ ...testState(), timelines: [state] }, { deliver: () => {}, nextFrame: () => {} });
  const editor = new Editor(show, { fetchContent: async () => ({ scene: SCENE, revision: 1, timeline }), fetchPeaks: async () => new Uint8Array(), nextFrame: () => {}, say: () => {}, ask: async () => true });
  editor.view.change({ scene: SCENE });
  editor.session.follow(SCENE);
  await vi.advanceTimersByTimeAsync(0);
  const dissolves = () => editor.session.timeline!.tracks[0].clips.map((clip) => clip.dissolve ?? 0);
  const moveTo = (at: number) => show.receive({ timelines: [{ ...state, position: at }] });
  return { editor, dissolves, moveTo };
}

test("a dissolve at the edit nearest the playhead, selected; a cut again; undo brings it back", async () => {
  const { editor, dissolves } = await open(7);
  editor.transitions.dissolve();
  expect(dissolves()).toEqual([0, 0, 1]);
  expect(editor.view.now.dissolve).toBe(3);
  editor.transitions.dissolve();
  expect(dissolves(), "one that is there stays").toEqual([0, 0, 1]);
  editor.transitions.cut();
  expect([dissolves(), editor.view.now.dissolve]).toEqual([[0, 0, 0], null]);
  editor.session.undo();
  expect(dissolves()).toEqual([0, 0, 1]);
  editor.session.redo();
  expect(dissolves()).toEqual([0, 0, 0]);
});

test("a selected dissolve goes first, and Delete makes it a cut", async () => {
  const { editor, dissolves, moveTo } = await open(3);
  editor.transitions.dissolve();
  editor.transitions.smoothCut();
  expect(dissolves(), "two frames, at 50 frames a second").toEqual([0, 0.04, 0]);
  moveTo(8);
  editor.transitions.changeLength(3);
  expect(dissolves()[1]).toBeCloseTo(0.1);
  editor.remove();
  expect([dissolves(), editor.view.now.dissolve]).toEqual([[0, 0, 0], null]);
});

test("snapping under a song: a beat long, longer and shorter by quarter beats, never below one", async () => {
  const { editor, dissolves } = await open(4.2, true);
  editor.transitions.dissolve();
  expect(dissolves()).toEqual([0, 0.5, 0]);
  editor.transitions.changeLength(2);
  expect(dissolves()).toEqual([0, 0.75, 0]);
  editor.transitions.changeLength(-10);
  expect(dissolves()).toEqual([0, 0.125, 0]);
  editor.view.select(3);
  editor.transitions.changeLength(1);
  expect(dissolves(), "the nearest dissolve, not the selected clip's edit").toEqual([0, 0.25, 0]);
});

test("a clip moved away from the edit takes its dissolve along, as one step to undo", async () => {
  const { editor, dissolves } = await open(7);
  editor.transitions.dissolve();
  const clip = editor.session.timeline!.tracks[0].clips[2];
  editor.session.change((now) => withClip(now, STAGE, { ...clip, start: 9 }));
  expect(dissolves()).toEqual([0, 0, 0]);
  editor.session.undo();
  expect(dissolves()).toEqual([0, 0, 1]);
});
