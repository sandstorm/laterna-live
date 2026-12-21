import type { TimelineState, UiState } from "../../../../generated/index.ts";
import type { Interruption } from "../../../../core/interruption/interruption.ts";
import { sceneById } from "../../../../core/scenes/scenes.ts";
import { timeText } from "./time-text.ts";

/** What the transport does with a timeline. */
export type TransportStep = { readonly do: "play" } | { readonly do: "stop" } | { readonly do: "seek"; readonly at: number };

/** What `step` on the timeline `scene` interrupts on air, to be asked first: it is on air and locked and stops or jumps, or it
 *  plays its songs and another one on air fades out (its picture stands then). Null: nothing. */
export function transportInterruption(state: UiState, scene: string, step: TransportStep): Interruption | null {
  const timeline = state.timelines.find((each) => each.scene === scene);
  if (!timeline) return null;
  if (step.do === "play") return timeline.playing && !timeline.fadingOut ? null : fadesOthers(state, timeline);
  if (!timeline.onAir || !timeline.locked) return null;
  const name = nameOf(state, scene);
  const onAir = mesWith(state, scene);
  if (step.do === "stop") return timeline.playing ? { question: `Stop ${name} on air?`, effects: [`${name} stands on ${list(onAir)}.`], onAir, confirm: "stop" } : null;
  return { question: `Move ${name} on air?`, effects: [`${name} jumps to ${timeText(step.at)} on ${list(onAir)}.`], onAir, confirm: "move" };
}

function fadesOthers(state: UiState, timeline: TimelineState): Interruption | null {
  if (!timeline.hasSongs) return null;
  const fading = state.timelines.filter((other) => other.scene !== timeline.scene && other.onAir && other.hasSongs && other.playing && !other.fadingOut);
  if (!fading.length) return null;
  const names = fading.map((other) => nameOf(state, other.scene));
  return {
    question: `Play ${nameOf(state, timeline.scene)} and fade out ${list(names)}?`,
    effects: names.map((name) => `${name} is on air: its songs fade out, then its picture stands.`),
    onAir: [...new Set(fading.flatMap((other) => mesWith(state, other.scene)))],
    confirm: "play",
  };
}

function nameOf(state: UiState, scene: string): string {
  return sceneById(state, scene)?.name ?? scene;
}

/** The MEs that have the scene on program. */
function mesWith(state: UiState, scene: string): string[] {
  return state.live.mes.filter((me) => me.program?.scene === scene).map((me) => me.name);
}

/** "A", "A and B", "A, B and C". */
function list(names: readonly string[]): string {
  return names.length < 2 ? names.join() : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}
