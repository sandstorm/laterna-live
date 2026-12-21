import type { MeEdit, Outputs } from "../../../../generated/index.ts";
import { ownFrameRate } from "../outputs/decklink.ts";
import { displayName, titleOf } from "../outputs/names.ts";
import { isFloating, type OutputRoute } from "../outputs/output.ts";
import { restartedDeckLinks } from "../plan/changes.ts";
import type { Plan } from "../plan/plan.ts";
import { meChanges } from "./me-edits.ts";

/** A change that interrupts the show, as it is asked about before it is sent. */
export interface Interruption {
  readonly question: string;
  /** what happens, a sentence each */
  readonly effects: readonly string[];
  /** the interrupted MEs that are on air now */
  readonly onAir: readonly string[];
  /** what the button says that does it */
  readonly confirm: string;
}

/** The show as it is, for what a change interrupts. */
export interface Situation {
  readonly info: Outputs;
  readonly applied: Plan;
  /** the MEs on air */
  readonly onAir: readonly string[];
}

/** Another frame rate for the show (laterna-switcher's `set_show_frame_rate`): no ME starts again, but those without a rate
 *  of their own change pace, their DeckLink outputs may open again and their displays switch. */
export function frameRateInterruption({ info, applied, onAir }: Situation, next: Plan): Interruption {
  const rate = `${next.frameRate} fps`;
  const own = info.mes.map(({ name }) => name).filter((me) => ownFrameRate(info, me) !== null);
  const following = info.mes.map(({ name }) => name).filter((me) => !own.includes(me));
  const restarted = restartedDeckLinks(applied, next, info);
  const isOnCard = (me: string) => applied.routes.some((route) => route.me === me && route.open && route.decklink !== undefined);
  const kept = following.filter((me) => isOnCard(me) && !restarted.includes(me));
  const paced = following.filter((me) => !kept.includes(me));
  const displays = applied.routes.filter((route) => following.includes(route.me) && isFullscreen(route)).map(({ display }) => displayName(display!, info));
  const effects = [
    paced.length && `${list(paced)}: ${rate} from then on, without a restart.`,
    restarted.length && `${list(restarted)}: the DeckLink outputs restart in the new mode, black for about a second.`,
    displays.length && `${list(displays)}: a fullscreen display switches to a mode for ${rate} if it has one, black for a moment.`,
    kept.length && `${list(kept)}: still at the rate of the DeckLink card.`,
    own.length && `${list(own)}: not touched (a frame rate of its own).`,
  ];
  return {
    question: `Change the show from ${applied.frameRate} to ${rate}?`,
    effects: effects.filter((effect) => typeof effect === "string"),
    onAir: onAir.filter((me) => following.includes(me)),
    confirm: `change to ${rate}`,
  };
}

/** Other MEs (laterna-switcher's `set_mes`): a changed one starts again in place; with more or fewer of them the whole
 *  process does. Null: nothing changes. */
export function mesInterruption(situation: Situation, before: readonly MeEdit[], after: readonly MeEdit[]): Interruption | null {
  if (before.length !== after.length) return processRestart(situation, before, after);
  const changed = after.flatMap((me) => {
    const was = before.find(({ name }) => name === me.was)!;
    const changes = meChanges(was, me, situation.applied.frameRate);
    return changes.length ? [{ name: was.name, changes }] : [];
  });
  if (!changed.length) return null;
  const names = changed.map(({ name }) => name);
  const others = before.map(({ name }) => name).filter((name) => !names.includes(name));
  return {
    question: `Restart ${list(names)} with the new settings?`,
    effects: [
      ...changed.map(({ name, changes }) => `${name}: ${changes.join(", ")}.`),
      ...names.map((name) => `${name} stops and starts again: ${blackOutputs(situation, name)}. Program and preview come back, its DSKs start off.`),
      ...(others.length ? [`${list(others)}: not touched.`] : []),
    ],
    onAir: situation.onAir.filter((me) => names.includes(me)),
    confirm: `restart ${list(names)}`,
  };
}

function processRestart({ info, applied, onAir }: Situation, before: readonly MeEdit[], after: readonly MeEdit[]): Interruption {
  const added = after.filter(({ was }) => was === null).map(({ name }) => name);
  const removed = before.map(({ name }) => name).filter((name) => !after.some(({ was }) => was === name));
  const lost = applied.routes.filter(({ me }) => removed.includes(me)).map((route) => titleOf(route, info).name);
  return {
    question: added.length ? `Add ${list(added)} and restart the switcher?` : `Remove ${list(removed)} and restart the switcher?`,
    effects: [
      ...(lost.length ? [`Goes with ${list(removed)}: ${lost.join(", ")}.`] : []),
      "The whole switcher starts again: every output of every ME is black for some seconds, and this page waits for it.",
      "Program and preview come back, all DSKs start off.",
    ],
    onAir,
    confirm: `${added.length ? "add" : "remove"} and restart`,
  };
}

function blackOutputs({ info, applied }: Situation, me: string): string {
  const outputs = applied.routes.filter((route) => route.me === me && route.open).map((route) => titleOf(route, info).name);
  return outputs.length ? `black for a moment on ${outputs.join(", ")}` : "it has no output that is on";
}

function isFullscreen(route: OutputRoute): boolean {
  return !!route.window && !!route.open && !isFloating(route);
}

/** "A", "A and B", "A, B and C". */
function list(names: readonly string[]): string {
  return names.length < 2 ? names.join() : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}
