import type { Interruption } from "../../../core/interruption/interruption.ts";
import type { FoundShowView, Me, SceneFolder, UiState } from "../../../generated/index.ts";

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

/** A folder of scenes taken out: no ME stops, but what is on air from it cannot be taken again. */
export function removeInterruption(state: UiState, folder: SceneFolder): Interruption {
  const group = state.show.groups.findIndex(({ name }) => name === folder.name);
  const goes = new Map(state.show.scenes.filter((scene) => scene.group === group).map((scene) => [scene.id, scene.look.name ?? scene.name]));
  const onAir = state.live.mes.map((me) => ({ me: me.name, scenes: shown(me).filter((scene) => goes.has(scene)).map((scene) => goes.get(scene)!) })).filter(({ scenes }) => scenes.length);
  return {
    question: `Take ${folder.name} out of the show?`,
    effects: [
      `Its ${count(folder.scenes, "scene")} can no longer be chosen.`,
      ...onAir.map(({ me, scenes }) => `${me} shows ${scenes.join(", ")}: on air until something else is taken, then it is gone.`),
      ...(state.timelines.length ? ["Timelines with these scenes are black where they come."] : []),
      `Nothing is deleted: ${folder.folder} stays on the disk with all that is set, and can be added again.`,
    ],
    onAir: onAir.map(({ me }) => me),
    confirm: "take out",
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
