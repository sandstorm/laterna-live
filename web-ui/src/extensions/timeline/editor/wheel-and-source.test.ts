import { beforeEach, expect, test, vi } from "vitest";
import type { Command, Timeline } from "../../../generated/index.ts";
import { Show } from "../../../core/show/show.ts";
import { testState } from "../../../testing/testing.ts";
import { clipsOn } from "../model/tracks/tracks.ts";
import { Editor } from "./editor.ts";

const SCENE = "g/show";
const STAGE = { me: "STAGE" };

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
});

async function open(position = 4) {
  const clip = (id: number, start: number, length: number) => ({ id, start, length, scene: "g/s2", fade: 0, fadeOut: 0 });
  const timeline: Timeline = { version: 1, songs: [], presets: {}, tracks: [{ target: STAGE, clips: [clip(1, 0, 10), clip(2, 10, 10)] }] };
  const state = { scene: SCENE, revision: 1, refused: 0, playing: false, fadingOut: false, position, onAir: false, locked: false, error: null, hasSongs: false };
  const sent: Command[] = [];
  const show = new Show({ ...testState(), timelines: [state] }, { deliver: (commands) => sent.push(...commands), nextFrame: () => {} });
  const editor = new Editor(show, { fetchContent: async () => ({ scene: SCENE, revision: 1, timeline }), fetchPeaks: async () => new Uint8Array(), nextFrame: () => {}, say: () => {}, ask: async () => true });
  editor.view.change({ scene: SCENE });
  editor.session.follow(SCENE);
  await vi.advanceTimersByTimeAsync(0);
  const spans = () => clipsOn(editor.session.timeline!, STAGE).map(({ start, length }) => [start, length]);
  return { editor, spans, sent };
}

test("turns of the wheel add up, and a pause makes them one step to undo", async () => {
  const { editor, spans } = await open();
  editor.wheel.turn("trimOut", 1);
  editor.wheel.turn("trimOut", 0.5);
  expect(spans()).toEqual([[0, 11.5], [11.5, 10]]);
  expect(editor.view.now.clip).toBe(1);
  await vi.advanceTimersByTimeAsync(1000);
  editor.session.undo();
  expect(spans()).toEqual([[0, 10], [10, 10]]);
});

test("a roll moves the edit nearest the playhead", async () => {
  const { editor, spans } = await open(9);
  editor.wheel.turn("roll", 2);
  expect(spans()).toEqual([[0, 12], [12, 8]]);
});

test("a source goes on PVW, and in at the playhead as long as In to Out", async () => {
  const { editor, spans, sent } = await open(4);
  editor.deck.pick(5);
  expect(sent.at(-1)).toEqual({ me: 0, do: "cue", scene: "g/s5" });
  editor.deck.markIn();
  vi.advanceTimersByTime(3000);
  editor.deck.markOut();
  editor.deck.put("smartInsert");
  expect(spans()).toEqual([[0, 3], [3, 10], [13, 10]]);
  expect(editor.session.timeline!.tracks[0].clips[0].scene).toBe("g/s5");
  expect(editor.view.now.clip).toBe(editor.session.timeline!.tracks[0].clips[0].id);
});
