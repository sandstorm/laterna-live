import { beforeEach, expect, test, vi } from "vitest";
import type { Command, Timeline } from "../../../generated/index.ts";
import { Show } from "../../../core/show/show.ts";
import { testState } from "../../../testing/testing.ts";
import { Editor } from "../editor/editor.ts";
import { EditedTimeline } from "./edited-timeline.ts";

const SCENE = "g/show";

beforeEach(() => vi.useFakeTimers());

async function testScreen({ onAir }: { onAir: boolean }) {
  const timeline: Timeline = { version: 1, songs: [], presets: {}, tracks: [] };
  const state = { scene: SCENE, revision: 1, refused: 0, playing: false, fadingOut: false, position: 0, onAir, locked: onAir, error: null, hasSongs: false };
  const sent: Command[] = [];
  const show = new Show({ ...testState(), timelines: [state] }, { deliver: (commands) => sent.push(...commands), nextFrame: (run) => run() });
  const editor = new Editor(show, { fetchContent: async () => ({ scene: SCENE, revision: 1, timeline }), fetchPeaks: async () => new Uint8Array(), nextFrame: () => {}, say: () => {}, ask: async () => true });
  editor.view.change({ scene: SCENE });
  editor.session.follow(SCENE);
  await vi.advanceTimersByTimeAsync(0);
  return { edited: new EditedTimeline(editor), editor, take: () => sent.splice(0) };
}

test("an open timeline is said again and again, and cued once; another screen ends it", async () => {
  const { edited, take } = await testScreen({ onAir: false });
  const open = { do: "editTimeline", scene: SCENE, view: "timeline" };
  edited.follow(SCENE);
  expect(take()).toEqual([open, { me: 0, do: "cue", scene: SCENE }]);
  edited.follow(SCENE);
  expect(take()).toEqual([]);
  vi.advanceTimersByTime(2000);
  expect(take()).toEqual([open, open]);
  edited.follow(null);
  vi.advanceTimersByTime(5000);
  expect(take()).toEqual([{ do: "closeTimeline", scene: SCENE }]);
});

test("one on air is not cued", async () => {
  const { edited, take } = await testScreen({ onAir: true });
  edited.follow(SCENE);
  expect(take()).toEqual([{ do: "editTimeline", scene: SCENE, view: "timeline" }]);
});

test("FULL VIEW off: the multiview's tiles, said at once; in Source mode the source's preview fills it", async () => {
  const { edited, editor, take } = await testScreen({ onAir: true });
  edited.follow(SCENE);
  take();
  editor.view.change({ fullView: false });
  edited.follow(SCENE);
  expect(take()).toEqual([{ do: "editTimeline", scene: SCENE, view: "tiles" }]);
  editor.view.change({ fullView: true, source: { scene: "g/s1", at: 8, in: null, out: null } });
  edited.follow(SCENE);
  expect(take()).toEqual([{ do: "editTimeline", scene: SCENE, view: "preview" }]);
});
