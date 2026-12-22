import { beforeEach, expect, test, vi } from "vitest";
import type { Command, Timeline } from "../../../generated/index.ts";
import { Show } from "../../../core/show/show.ts";
import { testState } from "../../../testing/testing.ts";
import { SCENE_SECONDS } from "../model/navigation/source-tape.ts";
import { clipsOn } from "../model/tracks/tracks.ts";
import { PAUSE_STEPS } from "./navigation.ts";
import { Editor } from "./editor.ts";

const SCENE = "g/show";
const STAGE = { me: "STAGE" };

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
});

/** Two clips on STAGE, 0–10 and 10–20, the playhead at `position`; `song`: under a song of 120 bpm whose beats are at 0.25 + k/2. */
async function open(position = 4, song = false) {
  const clip = (id: number, start: number, length: number) => ({ id, start, length, scene: "g/s2", fade: 0, fadeOut: 0 });
  const songs = song ? [{ id: 1, file: "a.mp3", start: 0, from: 0, length: 60, grid: { bpm: 120, first: 0.25, pins: [] }, parts: [] }] : [];
  const timeline: Timeline = { version: 1, songs, presets: {}, tracks: [{ target: STAGE, clips: [clip(1, 0, 10), clip(2, 10, 10)] }] };
  const state = { scene: SCENE, revision: 1, refused: 0, playing: false, fadingOut: false, position, onAir: false, locked: false, error: null, hasSongs: false };
  const sent: Command[] = [];
  const show = new Show({ ...testState(), timelines: [state] }, { deliver: (commands) => sent.push(...commands), nextFrame: () => {} });
  const editor = new Editor(show, { fetchContent: async () => ({ scene: SCENE, revision: 1, timeline }), fetchPeaks: async () => new Uint8Array(), nextFrame: () => {}, say: () => {}, ask: async () => true });
  editor.view.change({ scene: SCENE });
  editor.session.follow(SCENE);
  await vi.advanceTimersByTimeAsync(0);
  const spans = () => clipsOn(editor.session.timeline!, STAGE).map(({ start, length }) => [start, length]);
  const moveTo = (at: number) => show.receive({ timelines: [{ ...state, position: at }] });
  const seeks = () => sent.flatMap((command) => ("timeline" in command && command.do === "seek" ? [command.at] : []));
  return { editor, spans, sent, moveTo, seeks };
}

test("held, the wheel trims at the Smart Indicator; released, it is one step to undo", async () => {
  const { editor, spans } = await open(9);
  editor.wheel.hold("trimOut");
  expect(editor.wheel.now).toEqual({ edit: "trimOut", clip: 1 });
  editor.wheel.turn("trimOut", 25);
  editor.wheel.turn("trimOut", 25);
  expect(spans(), "50 frames at 50 frames a second").toEqual([[0, 11], [11, 10]]);
  await vi.advanceTimersByTimeAsync(2000);
  editor.wheel.turn("trimOut", -25);
  editor.wheel.end();
  expect([spans(), editor.wheel.now, editor.lastEdit]).toEqual([[[0, 10.5], [10.5, 10]], null, 10.5]);
  editor.session.undo();
  expect(spans(), "a pause does not split it").toEqual([[0, 10], [10, 10]]);
});

test("ROLL moves the edit at the Smart Indicator; TRIM IN works on the clip that starts there", async () => {
  const { editor, spans } = await open(11);
  editor.wheel.turn("roll", 100);
  editor.wheel.end();
  expect(spans()).toEqual([[0, 12], [12, 8]]);
  editor.wheel.turn("trimIn", 50);
  editor.wheel.end();
  expect([spans(), editor.view.now.clip]).toEqual([[[0, 12], [12, 7]], 2]);
});

test("with SNAP under a song an edit moves by beats and lands on one", async () => {
  const { editor, spans } = await open(9, true);
  editor.wheel.turn("trimOut", 1);
  expect(spans(), "the end goes to the next beat").toEqual([[0, 10.25], [10.25, 10]]);
  editor.wheel.turn("trimOut", 1);
  expect(spans()).toEqual([[0, 10.75], [10.75, 10]]);
  editor.view.change({ snaps: false });
  editor.wheel.end();
  expect(spans()[0][1], "what was turned stays as it was made").toBe(10.75);
  editor.wheel.turn("trimOut", 1);
  expect(spans()[0][1]).toBeCloseTo(10.77);
});

test("JOG: frames; with SNAP under a song beat by beat and the edits on the way; SCRL by bars", async () => {
  const { editor, seeks } = await open(9.6, true);
  editor.navigation.nudge(1, false, true);
  editor.navigation.nudge(1, false, true);
  editor.navigation.nudge(1, false, true);
  expect(seeks()).toEqual([9.75, 10, 10.25]);
  editor.navigation.nudge(1, true, false);
  expect(seeks().at(-1), "the next bar").toBe(12.25);
  editor.view.change({ snaps: false });
  editor.navigation.nudge(10, false, true);
  expect(seeks().at(-1)).toBeCloseTo(12.45);
});

test("SNAP without a song: a slow turn holds at an edit for a moment", async () => {
  const { editor, seeks, moveTo } = await open(9.95);
  editor.navigation.nudge(5, false, true);
  expect(seeks()).toEqual([10]);
  await vi.advanceTimersByTimeAsync(1000);
  moveTo(10);
  editor.navigation.nudge(PAUSE_STEPS, false, true);
  expect(seeks(), "held").toEqual([10]);
  editor.navigation.nudge(2, false, true);
  expect(seeks().at(-1)).toBeCloseTo(10.04);
  editor.navigation.nudge(30, false, false);
  expect(seeks().at(-1), "turned fast it does not hold").toBeCloseTo(10.64);
});

test("SPLIT cuts every clip at the playhead; on a split it joins it again; MOVE goes from edit to edit", async () => {
  const { editor, spans, moveTo } = await open(4);
  editor.splitOrJoin();
  expect(spans()).toEqual([[0, 4], [4, 6], [10, 10]]);
  editor.splitOrJoin();
  expect(spans()).toEqual([[0, 10], [10, 10]]);
  moveTo(2);
  editor.view.select(1);
  editor.wheel.turn("move", 3);
  editor.wheel.end();
  expect(spans()).toEqual([[0, 10], [10, 10]]);
  expect(editor.session.timeline!.tracks[0].clips.map(({ id }) => id), "clip 1 after clip 2").toEqual([2, 1]);
  editor.session.undo();
  expect(editor.session.timeline!.tracks[0].clips.map(({ id }) => id)).toEqual([1, 2]);
});

test("the source tape: 8 s a scene, the scene under the playhead on PVW, In and Out in its time", async () => {
  const { editor, spans, sent } = await open(4);
  editor.deck.pick(5);
  expect([sent.at(-1), editor.view.now.source?.at]).toEqual([{ me: 0, do: "cue", scene: "g/s5" }, 5 * SCENE_SECONDS]);
  editor.navigation.nudge(-50, false, true);
  expect([editor.view.now.source?.scene, sent.at(-1)]).toEqual(["g/s4", { me: 0, do: "cue", scene: "g/s4" }]);
  editor.navigation.nudge(100, false, false);
  editor.mark("in");
  editor.wheel.turn("trimOut", 150);
  expect(editor.view.now.source).toMatchObject({ scene: "g/s5", in: 41, out: 44 });
  editor.deck.put("smartInsert");
  expect(spans()).toEqual([[0, 3], [3, 10], [13, 10]]);
  expect(editor.session.timeline!.tracks[0].clips[0].scene).toBe("g/s5");
});

test("RVW plays the last edit from 2 s before to 2 s after it in full view, then goes back", async () => {
  const { editor, sent, seeks } = await open(15);
  editor.view.change({ fullView: false });
  editor.wheel.turn("trimOut", 0);
  editor.wheel.end();
  editor.review.start();
  expect([seeks().at(-1), sent.at(-1), editor.view.now.fullView]).toEqual([8, { timeline: SCENE, do: "play" }, true]);
  await vi.advanceTimersByTimeAsync(5000);
  expect([seeks().at(-1), editor.view.now.fullView, editor.review.isRunning]).toEqual([15, false, false]);
});

test("the playhead moved by hand is scrubbed (the monitor hears it); a playing timeline is not", async () => {
  const { editor, sent } = await open(4);
  const scrubs = () => sent.flatMap((command) => ("timeline" in command && command.do === "scrub" ? [command.at] : []));
  for (let k = 1; k <= 10; k++) {
    editor.navigation.nudge(1, false, false);
    await vi.advanceTimersByTimeAsync(5);
  }
  await vi.advanceTimersByTimeAsync(100);
  expect(scrubs().length, "every 20 ms, not every move").toBeLessThan(10);
  expect(scrubs().at(-1), "the last place is said").toBeCloseTo(4.2);
  sent.length = 0;
  editor.show.receive({ timelines: [{ ...editor.player.stateOf(SCENE)!, position: 5, playing: true }] });
  editor.seek(8);
  await vi.advanceTimersByTimeAsync(100);
  expect(scrubs()).toEqual([]);
});
