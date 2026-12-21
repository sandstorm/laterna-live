import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Clip, Command, Timeline, TimelineEdit } from "../../../generated/index.ts";
import { Show } from "../../../core/show/show.ts";
import { testState } from "../../../testing/testing.ts";
import { applied } from "../model/tracks/edits.ts";
import { withoutSong, withSong } from "../model/songs/songs.ts";
import { withClip, withoutClip } from "../model/tracks/placing.ts";
import { clipsOn, isRight } from "../model/tracks/tracks.ts";
import { EditingSession } from "./editing-session.ts";

const STAGE = { me: "STAGE" };
const LED = { me: "LED" };
const SCENE = "g/evening";

beforeEach(() => void vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] }));
afterEach(() => void vi.useRealTimers());

function clip(id: number, start: number, length: number): Clip {
  return { id, start, length, scene: "g/a", fade: 0, fadeOut: 0 };
}

/** A show that takes edits as the real one does: whole and without overlaps, or not at all. */
async function open(...clips: Clip[]) {
  let there: Timeline = { version: 1, songs: [], presets: {}, tracks: [{ target: STAGE, clips }] };
  const state = { scene: SCENE, revision: 1, refused: 0, playing: false, fadingOut: false, position: 0, onAir: false, locked: false, error: null, hasSongs: false };
  const frames: (() => void)[] = [];
  const sent: TimelineEdit[][] = [];
  const said: string[] = [];
  const report = () => show.receive({ timelines: [{ ...state }] });
  const take = (list: TimelineEdit[]) => {
    const next = applied(there, list);
    if (state.locked || !isRight(next)) state.refused++;
    else {
      there = next;
      state.revision++;
    }
  };
  const deliver = (commands: Command[]) => {
    for (const command of commands) {
      if (!("edits" in command)) continue;
      sent.push(command.edits);
      take(command.edits);
    }
  };
  const show = new Show({ ...testState(), timelines: [state] }, { deliver, nextFrame: (run) => frames.push(run) });
  const fetchContent = async () => ({ scene: SCENE, revision: state.revision, timeline: structuredClone(there) });
  const session = new EditingSession(show, { fetchContent, nextFrame: (run) => frames.push(run), say: (message) => said.push(message) });
  show.onDidChange(["timelines"], () => session.follow(SCENE));
  session.follow(SCENE);
  await vi.advanceTimersByTimeAsync(0);
  const spans = (timeline: Timeline | null, target = STAGE) => clipsOn(timeline!, target).map(({ id, start, length }) => [id, start, length]);
  return {
    session, state, sent, said, report,
    frame: () => frames.splice(0).forEach((run) => run()),
    settle: () => vi.advanceTimersByTimeAsync(2000),
    /** what someone else changes */
    others: (...list: TimelineEdit[]) => take(list),
    here: (target = STAGE) => spans(session.timeline, target),
    there: (target = STAGE) => spans(there, target),
  };
}

const moved = (id: number, start: number, target = STAGE) => (now: Timeline) => withClip(now, target, { ...clip(id, start, 4) });

test("a drag is live, goes out once a frame, and is one step to undo", async () => {
  const show = await open(clip(1, 0, 4), clip(2, 4, 4));
  const gesture = show.session.begin()!;
  gesture.update(moved(1, 1));
  gesture.update(moved(1, 2));
  expect([show.here(), show.sent.length]).toEqual([[[1, 2, 4], [2, 6, 2]], 0]);
  show.frame();
  gesture.update(moved(1, 20));
  gesture.end();
  expect(show.sent.length).toBe(2);
  expect([show.here(), show.there()]).toEqual([[[2, 4, 4], [1, 20, 4]], [[2, 4, 4], [1, 20, 4]]]);
  show.session.undo();
  expect([show.here(), show.there(), show.session.canUndo]).toEqual([[[1, 0, 4], [2, 4, 4]], [[1, 0, 4], [2, 4, 4]], false]);
  show.session.redo();
  expect(show.there()).toEqual([[2, 4, 4], [1, 20, 4]]);
});

test("songs are changed, told and taken back as clips are", async () => {
  const show = await open(clip(1, 0, 4));
  const song = (id: number, start: number) => ({ id, file: "a.mp3", start, from: 0, length: 60, grid: { bpm: 120, first: 0, pins: [] }, parts: [] });
  const songs = () => show.session.timeline!.songs.map(({ id, start, length }) => [id, start, length]);
  show.session.change((now) => withSong(now, song(7, 0)));
  show.session.change((now) => withSong(now, song(8, 50)));
  show.others({ do: "putClip", target: LED, clip: clip(2, 0, 4) });
  await show.settle();
  expect([songs(), show.here(LED)]).toEqual([[[7, 0, 50], [8, 50, 60]], [[2, 0, 4]]]);
  show.session.undo();
  expect(songs()).toEqual([[7, 0, 60]]);
  show.session.change((now) => withoutSong(now, 7));
  show.session.undo();
  await show.settle();
  expect([songs(), show.here(LED), show.said]).toEqual([[[7, 0, 60]], [[2, 0, 4]], []]);
});

test("a drag given up is as if it had not been", async () => {
  const show = await open(clip(1, 0, 4), clip(2, 4, 4));
  const gesture = show.session.begin()!;
  gesture.update(moved(1, 5));
  show.frame();
  gesture.end(false);
  expect([show.there(), show.session.canUndo]).toEqual([[[1, 0, 4], [2, 4, 4]], false]);
});

test("what others change comes in; undo takes back only what was done here", async () => {
  const show = await open(clip(1, 0, 4));
  show.session.change(moved(1, 10));
  show.others({ do: "putClip", target: LED, clip: clip(7, 0, 5) });
  show.report();
  await show.settle();
  expect(show.here(LED)).toEqual([[7, 0, 5]]);
  show.session.undo();
  expect([show.there(), show.there(LED)]).toEqual([[[1, 0, 4]], [[7, 0, 5]]]);
});

test("refused in the middle of a drag: it goes on, on what the show has", async () => {
  const show = await open(clip(1, 0, 4), clip(2, 10, 4), clip(3, 30, 4));
  const gesture = show.session.begin()!;
  gesture.update(moved(1, 8));
  show.frame();
  expect(show.there()).toEqual([[1, 8, 4], [2, 12, 2]]
    .concat([[3, 30, 4]]));
  // someone puts a clip where the drag goes next, which is not known here
  show.others({ do: "putClip", target: STAGE, clip: clip(9, 20, 8) });
  gesture.update(moved(1, 18));
  show.frame();
  show.report();
  await vi.advanceTimersByTimeAsync(0);
  expect(show.here()).toEqual([[2, 10, 4], [1, 18, 4], [9, 22, 6], [3, 30, 4]]);
  gesture.update(moved(1, 19));
  gesture.end();
  expect(show.there()).toEqual([[2, 10, 4], [1, 19, 4], [9, 23, 5], [3, 30, 4]]);
  expect(show.said).toEqual([]);
  show.session.undo();
  expect(show.there()).toEqual([[1, 0, 4], [2, 10, 4], [9, 20, 8], [3, 30, 4]]);
});

test("the drag ends while the show is asked: it is done all the same", async () => {
  const show = await open(clip(1, 0, 4));
  const gesture = show.session.begin()!;
  show.others({ do: "putClip", target: STAGE, clip: clip(9, 20, 8) });
  gesture.update(moved(1, 18));
  show.frame();
  show.report();
  gesture.end();
  await vi.advanceTimersByTimeAsync(0);
  expect([show.here(), show.there()]).toEqual([[[1, 18, 4], [9, 22, 6]], [[1, 18, 4], [9, 22, 6]]]);
  expect(show.session.canUndo).toBe(true);
});

test("refused with nothing in hand: dropped, with a message, and it is no step to undo", async () => {
  const show = await open(clip(1, 0, 4));
  show.others({ do: "putClip", target: STAGE, clip: clip(9, 20, 8) });
  show.session.change(moved(1, 18));
  expect(show.here()).toEqual([[1, 18, 4]]);
  show.report();
  await show.settle();
  expect(show.here()).toEqual([[1, 0, 4], [9, 20, 8]]);
  expect([show.said.length, show.session.canUndo]).toEqual([1, false]);
});

test("a list of someone else that was refused changes nothing here and says nothing", async () => {
  const show = await open(clip(1, 0, 4));
  show.session.change(moved(1, 10));
  await show.settle();
  show.state.refused++;
  show.report();
  await show.settle();
  expect([show.here(), show.said, show.session.canUndo]).toEqual([[[1, 10, 4]], [], true]);
});

test("an edit that stays wrong is not sent again and again while it is held", async () => {
  const show = await open(clip(1, 0, 4));
  const gesture = show.session.begin()!;
  const wrong = (now: Timeline): Timeline => ({ ...now, tracks: [{ target: STAGE, clips: [clip(1, 0, 4), clip(2, 1, 4)] }] });
  gesture.update(wrong);
  for (let k = 0; k < 10; k++) {
    show.frame();
    show.report();
    await vi.advanceTimersByTimeAsync(20);
  }
  expect(show.sent.length).toBeLessThan(3);
  gesture.end();
  show.report();
  await show.settle();
  expect([show.here(), show.said.length]).toEqual([[[1, 0, 4]], 1]);
});

test("locked while it is dragged: the drag is over", async () => {
  const show = await open(clip(1, 0, 4));
  const gesture = show.session.begin()!;
  show.state.locked = true;
  gesture.update(moved(1, 18));
  show.frame();
  show.report();
  await show.settle();
  gesture.update(moved(1, 30));
  expect([show.here(), show.said.length, show.session.isEditable]).toEqual([[[1, 0, 4]], 1, false]);
  expect(show.session.begin()).toBe(null);
});

test("undo that others made impossible says so and sends nothing", async () => {
  const show = await open(clip(1, 0, 4));
  show.session.change((now) => withoutClip(now, 1));
  show.others({ do: "putClip", target: STAGE, clip: clip(9, 2, 8) });
  show.report();
  await show.settle();
  show.session.undo();
  expect([show.sent.length, show.said.length, show.here()]).toEqual([1, 1, [[9, 2, 8]]]);
});
