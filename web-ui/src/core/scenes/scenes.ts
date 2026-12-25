import type { Param, ParamValue, Scene, SceneCommand, SceneControls, SceneLook, UiState } from "../../generated/index.ts";
import type { Shared, Show } from "../show/show.ts";

/** The scene `id` (undefined: the show has none, or none is meant). */
export function sceneById(state: UiState, id: string | null | undefined): Scene | undefined {
  return state.show.scenes.find((scene) => scene.id === id);
}

/** A scene's name for its id: its own name in its look, else the catalog's. */
export function nameOf(state: UiState, id: string): string {
  const scene = sceneById(state, id);
  return scene?.look.name || scene?.name || id;
}

/** Whether `scene` starts again when taken: as set in its look, else as it usually does. */
export function restartOf(scene: Scene): boolean {
  return scene.look.autoRestart ?? scene.usuallyRestarts;
}

/** The scene looks like `look` from now on. */
export function saveLook(show: Show, scene: Scene, look: SceneLook): void {
  show.change(lookIn(scene.id), look, { do: "setLook", scene: scene.id, look });
}

/** The scene whose controls are shown (SEL; null: none); shared with the APC and other pages. */
export function selectedScene(state: UiState): Scene | undefined {
  return sceneById(state, state.show.selected);
}

export function selectScene(show: Show, id: string | null): void {
  show.change(SELECTED, id, { do: "select", scene: id });
}

/** What is set for the scene; empty where nothing is. */
export function controlsOf(state: UiState, id: string): SceneControls {
  return state.controls[id] ?? {};
}

/** The control's value now: moved by the beat or the sound, else as set, else its default. */
export function valueNow(state: UiState, id: string, param: Param): ParamValue {
  return state.live.scenes[id]?.animationValues?.[param.name] ?? controlsOf(state, id).values?.[param.name] ?? param.default;
}

/** Sets the control `name` of scene `id`, at most once a frame. */
export function setValue(show: Show, id: string, name: string, value: ParamValue): void {
  show.sendSoon(`${id}\n${name}`, { scene: id, do: "setValue", name, value });
}

export function sendToScene(show: Show, scene: string, command: SceneCommand): void {
  show.send({ scene, ...command });
}

/** Whether the scene is on air on any ME: on PGM (or mixing into it), or in a DSK that is on. */
export function isOnAir(state: UiState, id: string): boolean {
  return state.live.mes.some((me) => {
    const mixingIn = me.transitionPosition != null && me.preview?.scene === id;
    return mixingIn || me.program?.scene === id || me.dsks.some((dsk) => dsk.source === id && dsk.level > 0);
  });
}

const SELECTED: Shared<string | null> = {
  key: "selected",
  of: (state) => state.show.selected,
  with: (state, selected) => ({ ...state, show: { ...state.show, selected } }),
};

const lookIn = (id: string): Shared<SceneLook | undefined> => ({
  key: `look ${id}`,
  of: (state) => sceneById(state, id)?.look,
  with: (state, look) => {
    const scenes = state.show.scenes.map((scene) => (scene.id === id && look ? { ...scene, look } : scene));
    return { ...state, show: { ...state.show, scenes } };
  },
});
