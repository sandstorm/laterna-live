import type { Interruption } from "../../../core/interruption/interruption.ts";
import type { FoundShowView, Me, UiState } from "../../../generated/index.ts";

/** Another show instead of the running one: the whole process starts again with it. */
export function openInterruption(state: UiState, current: string, { name, mes, scenes }: FoundShowView): Interruption {
  return {
    question: `Open ${name} instead of ${current}?`,
    effects: [
      "The switcher starts again: every output of every ME is black for some seconds, and this page waits for it.",
      `${name} has ${count(mes.length, "ME")} (${mes.join(", ")}) and ${count(scenes, "scene")}. It opens as it was left.`,
      `If it does not start, ${current} comes back by itself.`,
    ],
    onAir: state.live.mes.filter((me) => shown(me).length > 0).map(({ name: me }) => me),
    confirm: `open ${name}`,
  };
}

/** The scenes of an ME that are seen now. */
function shown({ program, dsks, fadeToBlack }: Me): string[] {
  if (fadeToBlack?.on) return [];
  return [program?.scene, ...dsks.filter(({ onAir }) => onAir).map(({ source }) => source)].filter((scene) => typeof scene === "string");
}

export function count(number: number, what: string): string {
  return `${number} ${what}${number === 1 ? "" : "s"}`;
}
