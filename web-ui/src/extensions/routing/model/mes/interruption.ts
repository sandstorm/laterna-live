import type { Interruption } from "../../../../core/interruption/interruption.ts";
import type { Outputs, Restart } from "../../../../generated/index.ts";
import { sourceName, titleOf } from "../outputs/names.ts";
import { filledDisplay, outputKey, type OutputRoute } from "../outputs/output.ts";
import { changesOf } from "../plan/changes.ts";
import { findOutput, type Plan } from "../plan/plan.ts";

/** The show as it is, for what a change interrupts. */
export interface Situation {
  readonly info: Outputs;
  readonly applied: Plan;
  /** the MEs on air */
  readonly onAir: readonly string[];
}

/** Everything that waits in `wanted`, applied: what the show says starts again for it (`restart`; undefined: nothing does any more).
 *  Null: it interrupts nothing. */
export function applyInterruption(situation: Situation, wanted: Plan, restart: Restart | undefined): Interruption | null {
  if (restart === undefined) return offAirInterruption(situation, wanted);
  const { info, applied, onAir } = situation;
  const changes = changesOf(applied, wanted, info).map((change) => `${change}.`);
  // (without a show.json there is nothing to start again from)
  if (!info.saves) return { question: "Apply this while the show runs?", effects: [...changes, "The outputs that change are black for a moment."], onAir, confirm: "apply" };
  if (restart !== "show") return meInterruption(situation, applied.mes[restart.me].name, changes);
  return {
    question: "Apply this and start the show again?",
    effects: [
      ...changes,
      "Everything is closed in order and opened anew: every output of every ME is black for some seconds, and this page waits for it.",
      "Program and preview come back, all DSKs start off.",
      "If the show does not start so, it goes back to how it is now. An output that does not open stays black (OUTPUT DOWN).",
    ],
    onAir,
    confirm: "apply and restart",
  };
}

/** Outputs that stop showing an ME that is on air when `wanted` is applied while the show runs: removed, off, or no longer full screen. Null: none. */
export function offAirInterruption({ info, applied, onAir }: Situation, wanted: Plan): Interruption | null {
  const stops = (route: OutputRoute) => {
    const then = findOutput(wanted, outputKey(route));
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

/** Only the ME called `name` starts again. */
function meInterruption(situation: Situation, name: string, changes: readonly string[]): Interruption {
  const others = situation.applied.mes.map((me) => me.name).filter((other) => other !== name);
  return {
    question: `Restart ${name} with the new settings?`,
    effects: [
      ...changes,
      `${name} stops and starts again: ${blackOutputs(situation, name)}. Program and preview come back, its DSKs start off.`,
      ...(others.length ? [`${list(others)}: not touched.`] : []),
    ],
    onAir: situation.onAir.filter((me) => me === name),
    confirm: `restart ${name}`,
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
