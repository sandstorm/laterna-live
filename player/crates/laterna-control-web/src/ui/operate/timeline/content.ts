// What is in the open timeline: fetched when the show has another version of it, changed here at once and told to the show
// edit by edit. Undo takes back what was done on this page, not what others did meanwhile.
import { byId, getJson } from "../../common.ts";
import type { Timeline, TimelineContent, TimelineEdit, TimelineState } from "../../generated/index.ts";
import { currentState, redraw, send } from "../link.ts";
import { ui } from "../ui.ts";
import { edited, edits } from "./model.ts";

/** no change here for this long (ms): what the show has counts (an edit is there and back by then) */
const SETTLED_MS = 600;

let content: TimelineContent | null = null;
/** counts what is shown: another number, drawn again */
let version = 0;
/** as the show was last told */
let told: Timeline | null = null;
/** before the drag that is going on */
let before: Timeline | null = null;
let changedAt = -Infinity;
let fetching = false;

interface Step {
  undo: TimelineEdit[];
  redo: TimelineEdit[];
}
let done: Step[] = [];
let undone: Step[] = [];

/** The open timeline's state (undefined: none is open). */
export function openTimeline(): TimelineState | undefined {
  return currentState().timelines.find((timeline) => timeline.scene === ui.timeline);
}
/** What is in it (null: not here yet). */
export function timeline(): Timeline | null {
  return content && content.scene === ui.timeline ? content.timeline : null;
}
export const contentVersion = (): number => version;
export const canUndo = (): boolean => done.length > 0;
export const canRedo = (): boolean => undone.length > 0;

/** It is here and may be changed. */
export function editable(): boolean {
  const state = openTimeline();
  return !!state && !state.locked && !state.error && timeline() !== null;
}

/** With every state: fetched when the show has another version. */
export function follow(): void {
  const state = openTimeline();
  if (!state || fetching || before) return;
  if (content?.scene !== state.scene) {
    done = undone = [];
    void load(state.scene);
  } else if (content.revision !== state.revision && performance.now() - changedAt > SETTLED_MS) void load(state.scene);
}

async function load(scene: string): Promise<void> {
  fetching = true;
  const from = performance.now();
  try {
    const received = await getJson<TimelineContent>(`/api/timeline?scene=${encodeURIComponent(scene)}`);
    // (changed here meanwhile: this one is older than that)
    if (scene === ui.timeline && changedAt < from && !before) {
      content = received;
      told = received.timeline;
      version++;
    }
  } catch {
    // the connection is down (link.ts says so): the next state asks again
  }
  fetching = false;
  redraw();
}

let frame = 0;
/** Tells the show what is different from what it was last told, with the next frame. */
function tellSoon(): void {
  frame ||= requestAnimationFrame(tell);
}
function tell(): void {
  cancelAnimationFrame(frame);
  frame = 0;
  if (!content || !told) return;
  const list = edits(told, content.timeline);
  told = content.timeline;
  if (list.length) send({ timeline: content.scene, do: "edit", edits: list });
}

function show(next: Timeline): void {
  content = { ...content!, timeline: next };
  version++;
  changedAt = performance.now();
  tellSoon();
  // (an edit the show refused changes nothing there: what it has is fetched again)
  setTimeout(() => {
    if (content && !before && performance.now() - changedAt >= SETTLED_MS) void load(content.scene);
  }, SETTLED_MS + 20);
}

/** A drag begins: all of it is one step to undo. */
export function begin(): Timeline | null {
  if (!editable()) return null;
  before ??= timeline();
  return before;
}
/** The timeline is `next` while the drag goes on; the show has it at once. */
export function during(next: Timeline): void {
  if (!before) return;
  show(next);
  redraw();
}
/** The drag is over; `keep` false: as if there had been none. */
export function end(keep = true): void {
  if (!before || !content) return;
  const from = before;
  if (!keep) show(from);
  before = null;
  tell();
  const undo = edits(content.timeline, from);
  if (keep && undo.length) {
    done.push({ undo, redo: edits(from, content.timeline) });
    undone = [];
  }
  redraw();
}

/** Changes the timeline, as one step to undo. */
export function change(how: (now: Timeline) => Timeline): void {
  const now = begin();
  if (!now) {
    byId("hint").textContent = openTimeline()?.locked ? "locked: it is on air" : "";
    return;
  }
  during(how(now));
  end();
}

function step(from: Step[], to: Step[], list: (step: Step) => TimelineEdit[]): void {
  const now = timeline();
  if (!now || before || !editable()) return;
  const step = from.pop();
  if (!step) return;
  to.push(step);
  show(edited(now, list(step)));
  redraw();
}
export const undo = (): void => step(done, undone, (step) => step.undo);
export const redo = (): void => step(undone, done, (step) => step.redo);
