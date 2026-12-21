import type { Interruption } from "../../../../core/interruption/interruption.ts";
import type { MeEdit, Outputs } from "../../../../generated/index.ts";
import { sourceName, titleOf } from "../outputs/names.ts";
import { filledDisplay, outputKey, type OutputRoute } from "../outputs/output.ts";
import { changesOf } from "../plan/changes.ts";
import { livePart } from "../plan/drastic.ts";
import { findOutput, type Plan } from "../plan/plan.ts";
import { meChanges } from "./me-edits.ts";

/** The show as it is, for what a change interrupts. */
export interface Situation {
  readonly info: Outputs;
  readonly applied: Plan;
  /** the MEs on air */
  readonly onAir: readonly string[];
}

/** Everything that waits in `wanted` (`livePart`), applied: the show starts again for it. */
export function applyInterruption({ info, applied, onAir }: Situation, wanted: Plan): Interruption {
  const changes = changesOf(livePart(applied, wanted), wanted, info).map((change) => `${change}.`);
  // (without a show.json there is nothing to start again from)
  if (!info.saves) return { question: "Apply this while the show runs?", effects: [...changes, "The outputs that change are black for a moment."], onAir, confirm: "apply" };
  return {
    question: "Apply this and start the show again?",
    effects: [
      ...changes,
      "Everything is closed in order and opened anew: every output of every ME is black for some seconds, and this page waits for it.",
      "Program and preview come back, all DSKs start off.",
      "If the show does not start so, it goes back to how it is now.",
    ],
    onAir,
    confirm: "apply and restart",
  };
}

/** Outputs that would stop showing an ME that is on air, at once: removed, off, or no longer full screen. Null: none. */
export function offAirInterruption({ info, applied, onAir }: Situation, wanted: Plan): Interruption | null {
  const next = livePart(applied, wanted);
  const stops = (route: OutputRoute) => {
    const then = findOutput(next, outputKey(route));
    return !then?.open || (filledDisplay(route) !== null && filledDisplay(then) === null);
  };
  const lost = applied.routes.filter((route) => route.open && onAir.includes(route.me) && stops(route));
  if (!lost.length) return null;
  const names = list(lost.map((route) => titleOf(route, info).name));
  return {
    question: `Take ${names} off air?`,
    effects: lost.map((route) => `${titleOf(route, info).name} (${titleOf(route, info).what}) no longer shows ${sourceName(route)}.`),
    onAir: onAir.filter((me) => lost.some((route) => route.me === me)),
    confirm: "take it off air",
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

/** "A", "A and B", "A, B and C". */
function list(names: readonly string[]): string {
  return names.length < 2 ? names.join() : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}
