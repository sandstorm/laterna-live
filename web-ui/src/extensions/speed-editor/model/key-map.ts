import type { SpeedEditorKey } from "../../../generated/index.ts";

/** What the wheel moves: the playhead (three ways, as in Resolve), a clip's edges or contents, or a transition's length. */
export type Wheel = Navigation | "trimIn" | "trimOut" | "roll" | "slipSource" | "slipDestination" | "transitionDuration";

/** The playhead: at a speed (SHTL), frame by frame (JOG), fast (SCRL). In Source mode: through the scenes. */
export type Navigation = "shuttle" | "jog" | "scroll";

/** Source mode: edits put the source into the timeline; Timeline mode: edits change it. The page says which it is. */
export type Mode = "source" | "timeline";

/** An action of the page to run (`timeline.split`, …), with what it is given. One that is not there is left out. */
export interface ActionCall {
  readonly action: string;
  readonly args: readonly unknown[];
}

/** The Speed Editor's own state on this page. */
export interface Deck {
  readonly wheel: Wheel;
  /** the way the playhead goes when the wheel moves it (the last of SHTL, JOG, SCRL) */
  readonly navigation: Navigation;
  /** the wheel (steps) where shuttling stands still */
  readonly shuttleRest: number;
  /** steps turned in Source mode that did not make a whole scene yet */
  readonly sourceTurn: number;
}

export const START: Deck = { wheel: "jog", navigation: "jog", shuttleRest: 0, sourceTurn: 0 };

/** How far the wheel goes (in its steps, `RAW_PER_STEP`): to be tuned on the device. */
export const WHEEL = {
  /** seconds per step: JOG, and every edit by the wheel */
  jog: 0.04,
  /** seconds per step: SCRL */
  scroll: 0.5,
  /** times as fast as playing per step away from where shuttling stands still */
  shuttle: 0.25,
  /** the fastest shuttle, both ways */
  fastestShuttle: 16,
  /** a dissolve's steps (frames, or quarter beats when snapping) per step: TRANS DUR */
  transition: 0.5,
  /** steps from one scene to the next in Source mode */
  perScene: 6,
};

/** What a key press does: actions to run and the deck after it. `jog`: where the wheel is (steps). */
export type KeyStep = (deck: Deck, jog: number) => { deck?: Deck; run?: ActionCall[] };

const call = (action: string, ...args: unknown[]): ActionCall => ({ action: `timeline.${action}`, args });
const runs =
  (...calls: ActionCall[]): KeyStep =>
  () => ({ run: calls });

/** A wheel mode: chosen, or (pressed again) back to the playhead. The edit under way ends. */
const wheel =
  (mode: Wheel): KeyStep =>
  (deck, jog) => {
    const isNavigation = mode === "shuttle" || mode === "jog" || mode === "scroll";
    const next = isNavigation ? { ...deck, wheel: mode, navigation: mode, shuttleRest: jog } : { ...deck, wheel: deck.wheel === mode ? deck.navigation : mode };
    return { deck: next, run: [call("endWheelEdit")] };
  };

/** STOP/PLAY: a shuttle stops; else it plays or stops. */
const stopPlay: KeyStep = (deck, jog) => (deck.wheel === "shuttle" && shuttleSpeed(deck, jog) !== 0 ? { deck: { ...deck, shuttleRest: jog } } : { run: [call("play")] });

/** ESC: no marks, the wheel moves the playhead again. */
const escape: KeyStep = (deck) => ({ deck: { ...deck, wheel: deck.navigation }, run: [call("endWheelEdit"), call("clearMarks")] });

const cam = (column: number): KeyStep => runs(call("pickSource", column));

/** What each key does, in both modes (the page's README has the table for people). Keys not here do nothing. */
export const KEYS: Partial<Record<SpeedEditorKey, KeyStep>> = {
  source: runs(call("sourceMode", true)),
  timeline: runs(call("sourceMode", false)),
  shuttle: wheel("shuttle"),
  jog: wheel("jog"),
  scroll: wheel("scroll"),
  trimIn: wheel("trimIn"),
  trimOut: wheel("trimOut"),
  roll: wheel("roll"),
  slipSource: wheel("slipSource"),
  slipDestination: wheel("slipDestination"),
  transitionDuration: wheel("transitionDuration"),
  in: runs(call("markIn")),
  out: runs(call("markOut")),
  escape,
  stopPlay,
  cut: runs(call("cut")),
  dissolve: runs(call("dissolve")),
  transition: runs(call("dissolve")),
  smoothCut: runs(call("smoothCut")),
  split: runs(call("split")),
  rippleDelete: runs(call("rippleDelete")),
  snap: runs(call("snap")),
  fullView: runs(call("fitAll")),
  closeUp: runs(call("fitSelected")),
  smartInsert: runs(call("putSource", "smartInsert")),
  append: runs(call("putSource", "append")),
  rippleOverwrite: runs(call("putSource", "rippleOverwrite")),
  sourceOverwrite: runs(call("putSource", "sourceOverwrite")),
  placeOnTop: runs(call("putSource", "placeOnTop")),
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

/** After `key` was pressed. */
export function press(deck: Deck, key: SpeedEditorKey, jog: number): { deck: Deck; run: ActionCall[] } {
  const step = KEYS[key]?.(deck, jog) ?? {};
  return { deck: step.deck ?? deck, run: step.run ?? [] };
}

/** After the wheel turned `steps` (it is at `jog` now), in `mode`. Shuttling is not here: it goes on by itself (`shuttleSpeed`). */
export function turn(deck: Deck, steps: number, mode: Mode): { deck: Deck; run: ActionCall[] } {
  const { wheel } = deck;
  if (wheel === "transitionDuration") return { deck, run: [call("wheelEdit", wheel, steps * WHEEL.transition)] };
  if (wheel !== "shuttle" && wheel !== "jog" && wheel !== "scroll") return { deck, run: [call("wheelEdit", wheel, steps * WHEEL.jog)] };
  if (mode === "source") return throughScenes(deck, steps);
  return { deck, run: wheel === "shuttle" ? [] : [call("seekBy", steps * WHEEL[wheel])] };
}

/** In Source mode the wheel goes from scene to scene. */
function throughScenes(deck: Deck, steps: number): { deck: Deck; run: ActionCall[] } {
  const turned = deck.sourceTurn + steps;
  const scenes = Math.trunc(turned / WHEEL.perScene);
  return { deck: { ...deck, sourceTurn: turned - scenes * WHEEL.perScene }, run: scenes ? [call("stepSource", scenes)] : [] };
}

/** How fast the playhead goes while shuttling, with the wheel at `jog` (times as fast as playing; back: negative). */
export function shuttleSpeed(deck: Deck, jog: number): number {
  if (deck.wheel !== "shuttle") return 0;
  const speed = Math.round((jog - deck.shuttleRest) * WHEEL.shuttle * 4) / 4;
  return Math.max(-WHEEL.fastestShuttle, Math.min(WHEEL.fastestShuttle, speed));
}
