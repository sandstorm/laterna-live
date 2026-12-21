import type { Scene, UiState } from "../../../generated/index.ts";
import { columnsInOrder } from "../../../core/arrangement/arrangement.ts";
import { controlsOf, nameOf } from "../../../core/scenes/scenes.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { SceneToAdd } from "../model/dragging/clip-drag.ts";
import "./scene-library.css";

/** The scenes a clip can show, in the grid's order: all but the timelines. */
export function clipScenes(state: UiState): Scene[] {
  return columnsInOrder(state)
    .map((k) => state.show.scenes[k])
    .filter((scene) => scene.kind !== "timeline");
}

export function sceneToAdd(state: UiState, scene: string, preset?: number): SceneToAdd {
  return { scene, presets: controlsOf(state, scene).presets ?? {}, preset };
}

/** What a tile shows of its scene. */
export function tileContent(state: UiState, scene: Scene): { name: HTMLElement; picture: object } {
  const name = html`<span class="scene-tile__name">${nameOf(state, scene.id)}</span>`;
  return { name, picture: scene.thumbnail ? { backgroundImage: `url("${scene.thumbnail}")` } : {} };
}
