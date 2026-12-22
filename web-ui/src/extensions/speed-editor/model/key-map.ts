import type { SpeedEditorKey, SpeedEditorWheel } from "../../../generated/index.ts";
import { gain, isSlow, shuttleSpeed, type Pace } from "./wheel-gear.ts";

/** What the wheel moves when no edit key is held: the playhead at a speed (SHTL), by frames (JOG), by seconds (SCRL). */
export type Navigation = "shuttle" | "jog" | "scroll";

/** What the wheel edits while a key is held (the timeline extension's `WheelEdit`). */
export type WheelEdit = "trimIn" | "trimOut" | "roll" | "slide" | "slipSource" | "slipDestination" | "transitionDuration" | "move";

/** An action of the page to run (`timeline.split`, …), with what it is given. One that is not there is left out. */
export interface ActionCall {
  readonly action: string;
  readonly args: readonly unknown[];
}

/** A second press of a key this soon (ms) after the first is a double press (Resolve's "double press"). */
export const DOUBLE_MS = 400;

/** The Speed Editor's own state on this page. */
export interface Deck {
  readonly navigation: Navigation;
  /** the edit made while its key is held (null: the wheel moves the playhead) */
  readonly editing: WheelEdit | null;
  /** the last key pressed, and when (ms): the next press of it soon after is a double press */
  readonly last: { readonly key: SpeedEditorKey; readonly at: number } | null;
  /** the key whose last press was a double press (null: none) */
  readonly doubled: SpeedEditorKey | null;
  /** a press that does something only if no second one follows (SPLIT: a second one is MOVE), and when (ms) */
  readonly waiting: { readonly key: SpeedEditorKey; readonly at: number } | null;
  /** SHTL stopped by STOP/PLAY: it stands until the wheel is back in the middle */
  readonly halted: boolean;
}

export const START: Deck = { navigation: "jog", editing: null, last: null, doubled: null, waiting: null, halted: false };

/** What came from the device since the last time: keys pressed, keys held now, the wheel's steps, where it stands (SHTL), when. */
export interface Happened {
  readonly pressed: readonly SpeedEditorKey[];
  readonly held: readonly SpeedEditorKey[];
  readonly steps: number;
  readonly shuttle: number;
  readonly at: number;
  readonly pace: Pace | null;
}

const call = (action: string, ...args: unknown[]): ActionCall => ({ action: `timeline.${action}`, args });

/** What a key press does: actions to run and the deck after it. */
type KeyStep = (deck: Deck, shuttle: number) => { deck?: Deck; run?: ActionCall[] };

const runs =
  (...calls: ActionCall[]): KeyStep =>
  () => ({ run: calls });

const navigate =
  (navigation: Navigation): KeyStep =>
  (deck) => ({ deck: { ...deck, navigation, halted: false } });

/** STOP/PLAY: a shuttle stops; else it plays or stops. */
const stopPlay: KeyStep = (deck, shuttle) => (isShuttling(deck, shuttle) ? { deck: { ...deck, halted: true } } : { run: [call("play")] });

const cam = (column: number): KeyStep => runs(call("pickSource", column));

/** What each key does when pressed once (the page's README has the table for people). The edit keys do their work while held
 *  (`HELD`). Keys not here do nothing. */
export const KEYS: Partial<Record<SpeedEditorKey, KeyStep>> = {
  source: runs(call("sourceMode", true)),
  timeline: runs(call("sourceMode", false)),
  shuttle: navigate("shuttle"),
  jog: navigate("jog"),
  scroll: navigate("scroll"),
  in: runs(call("markIn")),
  out: runs(call("markOut")),
  escape: runs(call("clearMarks")),
  stopPlay,
  cut: runs(call("cut")),
  dissolve: runs(call("dissolve")),
  transition: runs(call("dissolve")),
  smoothCut: runs(call("smoothCut")),
  split: runs(call("splitOrJoin")),
  rippleDelete: runs(call("rippleDelete")),
  snap: runs(call("snap")),
  fullView: runs(call("fullView")),
  closeUp: runs(call("fitSelected")),
  smartInsert: runs(call("putSource", "smartInsert")),
  append: runs(call("putSource", "append")),
  rippleOverwrite: runs(call("putSource", "rippleOverwrite")),
  sourceOverwrite: runs(call("putSource", "sourceOverwrite")),
  placeOnTop: runs(call("putSource", "placeOnTop")),
  // (Resolve's live overwrite records what is live at the playhead: here the camera as it is now)
  liveOverwrite: runs(call("keyCamera")),
  cam1: cam(0),
  cam2: cam(1),
  cam3: cam(2),
  cam4: cam(3),
  cam5: cam(4),
  cam6: cam(5),
  cam7: cam(6),
  cam8: cam(7),
  cam9: cam(8),
};

/** What a second press soon after the first does, as printed under the key (ESC: UNDO, FULL VIEW: RVW, IN/OUT: CLR, TRANS DUR: SET,
 *  CLOSE UP: the whole timeline in view). The first press did its own already. */
export const DOUBLES: Partial<Record<SpeedEditorKey, KeyStep>> = {
  escape: runs(call("undo")),
  // (the first press turned the full view; the review shows it whole by itself)
  fullView: runs(call("fullView"), call("review")),
  in: runs(call("clearMark", "in")),
  out: runs(call("clearMark", "out")),
  transitionDuration: runs(call("setTransition")),
  closeUp: runs(call("fitAll")),
};

/** Keys whose single press waits whether a second one follows (SPLIT pressed twice and held is MOVE, not two splits). */
const WAITS: readonly SpeedEditorKey[] = ["split"];

/** The edit each key makes while held; pressed twice and held, the second one (ROLL: SLIDE, SPLIT: MOVE). */
const HELD: Partial<Record<SpeedEditorKey, readonly [WheelEdit | null, WheelEdit]>> = {
  trimIn: ["trimIn", "trimIn"],
  trimOut: ["trimOut", "trimOut"],
  roll: ["roll", "slide"],
  slipSource: ["slipSource", "slipSource"],
  slipDestination: ["slipDestination", "slipDestination"],
  transitionDuration: ["transitionDuration", "transitionDuration"],
  split: [null, "move"],
};

/** The deck and the actions after what `happened`. */
export function follow(deck: Deck, happened: Happened): { deck: Deck; run: ActionCall[] } {
  const pressed = happened.pressed.reduce((now, key) => pressedOnce(now, key, happened), { deck, run: [] as ActionCall[] });
  const editing = editOf(happened.held, pressed.deck.doubled);
  const turned = editing ?? deck.editing;
  const run = [...pressed.run];
  if (editing && editing !== deck.editing) run.push(...(deck.editing ? [call("endWheelEdit")] : []), call("holdWheelEdit", editing));
  if (happened.steps) run.push(...turn(pressed.deck, turned, happened));
  if (deck.editing && editing !== deck.editing && !editing) run.push(call("endWheelEdit"));
  const halted = pressed.deck.halted && Math.abs(shuttleSpeed(happened.shuttle)) > 0;
  return { deck: { ...pressed.deck, editing, halted }, run };
}

/** A press that waited long enough without a second one does its work now (`at`, ms). */
export function settle(deck: Deck, at: number): { deck: Deck; run: ActionCall[] } {
  const { waiting } = deck;
  if (!waiting || at - waiting.at < DOUBLE_MS) return { deck, run: [] };
  const step = KEYS[waiting.key]?.(deck, 0) ?? {};
  return { deck: { ...(step.deck ?? deck), waiting: null }, run: step.run ?? [] };
}

/** How the wheel is to report: where it stands while it shuttles, else its steps. */
export function wheelOf(deck: Deck): SpeedEditorWheel {
  return deck.navigation === "shuttle" && !deck.editing ? "absolute" : "relative";
}

/** How fast the playhead goes while shuttling, with the wheel at `shuttle` (times as fast as playing; back: negative). */
export function shuttling(deck: Deck, shuttle: number): number {
  return isShuttling(deck, shuttle) ? shuttleSpeed(shuttle) : 0;
}

function isShuttling(deck: Deck, shuttle: number): boolean {
  return deck.navigation === "shuttle" && !deck.editing && !deck.halted && shuttleSpeed(shuttle) !== 0;
}

/** After `key` went down: its single or double press. */
function pressedOnce({ deck, run }: { deck: Deck; run: ActionCall[] }, key: SpeedEditorKey, { at, shuttle }: Happened): { deck: Deck; run: ActionCall[] } {
  const isDouble = isSecondPress(deck, key, at);
  const marked: Deck = { ...deck, last: isDouble ? null : { key, at }, doubled: isDouble ? key : null, waiting: null };
  const waits = WAITS.includes(key);
  if (!isDouble && waits) return { deck: { ...marked, waiting: { key, at } }, run };
  const step = stepOf(key, isDouble, waits)?.(marked, shuttle);
  return { deck: step?.deck ?? marked, run: [...run, ...(step?.run ?? [])] };
}

function isSecondPress({ last }: Deck, key: SpeedEditorKey, at: number): boolean {
  return last?.key === key && at - last.at <= DOUBLE_MS;
}

/** What a press does: once, or the second of two (a key without a double press does its work again, one that waits nothing). */
function stepOf(key: SpeedEditorKey, isDouble: boolean, waits: boolean): KeyStep | undefined {
  if (!isDouble) return KEYS[key];
  return DOUBLES[key] ?? (waits ? undefined : KEYS[key]);
}

/** The edit of the first edit key held (null: none is). */
function editOf(held: readonly SpeedEditorKey[], doubled: SpeedEditorKey | null): WheelEdit | null {
  for (const key of held) {
    const edits = HELD[key];
    const edit = edits?.[key === doubled ? 1 : 0];
    if (edit) return edit;
  }
  return null;
}

/** The wheel's steps: to the edit held, else to the playhead (JOG and SCRL; SHTL goes by where the wheel stands). */
function turn(deck: Deck, editing: WheelEdit | null, { steps, pace }: Happened): ActionCall[] {
  const geared = steps * gain(pace);
  if (editing) return [call("wheelEdit", editing, geared)];
  if (deck.navigation === "shuttle") return [];
  return [call("nudge", geared, deck.navigation === "scroll", isSlow(pace))];
}
