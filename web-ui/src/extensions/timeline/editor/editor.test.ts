import { beforeEach, expect, test, vi } from "vitest";
import type { Timeline } from "../../../generated/index.ts";
import { Show } from "../../../core/show/show.ts";
import { testState } from "../../../testing/testing.ts";
import { Editor } from "./editor.ts";

const SCENE = "g/show";

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
});

async function open() {
  const song = { id: 1, file: "a.mp3", start: 0, from: 0, length: 10, grid: { bpm: 120, first: 0, pins: [] }, parts: [] };
  const clip = { id: 1, start: 0, length: 10, scene: "g/a", fade: 0, fadeOut: 0 };
  const timeline: Timeline = { version: 1, songs: [song], presets: {}, tracks: [{ target: { me: "STAGE" }, clips: [clip] }] };
  const state = { scene: SCENE, revision: 1, refused: 0, playing: false, fadingOut: false, position: 4, onAir: false, locked: false, error: null, hasSongs: false };
  const show = new Show({ ...testState(), timelines: [state] }, { deliver: () => {}, nextFrame: () => {} });
  const editor = new Editor(show, { fetchContent: async () => ({ scene: SCENE, revision: 1, timeline }), fetchPeaks: async () => new Uint8Array(), nextFrame: () => {}, say: () => {}, ask: async () => true });
  editor.view.change({ scene: SCENE });
  editor.session.follow(SCENE);
  await vi.advanceTimersByTimeAsync(0);
  const counts = () => [editor.session.timeline!.songs.length, editor.session.timeline!.tracks[0].clips.length];
  return { editor, counts };
}

test("locked songs stay as they are; the clips can be changed", async () => {
  const { editor, counts } = await open();
  editor.view.lockSongs(true);
  editor.view.selectSong(1);
  editor.split();
  editor.remove();
  expect(counts()).toEqual([1, 1]);
  editor.view.select(1);
  editor.split();
  expect(counts()).toEqual([1, 2]);
  editor.view.lockSongs(false);
  editor.view.selectSong(1);
  editor.remove();
  expect(counts()).toEqual([0, 2]);
});

test("the lock is still there when the page is opened again", async () => {
  const { editor } = await open();
  editor.view.lockSongs(true);
  expect((await open()).editor.canEditSongs).toBe(false);
});
