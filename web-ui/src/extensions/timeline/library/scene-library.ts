import type { Scene } from "../../../generated/index.ts";
import { nameOf } from "../../../core/scenes/scenes.ts";
import { html, morphChildren } from "../../../hosts/dom/dom.ts";
import { BuiltFrom } from "../built-from.ts";
import type { Editor } from "../editor/editor.ts";
import { clipScenes, tileContent } from "./scene-tile.ts";

/** Drags the scene pressed with `down` into a track; `ghost` is under the pointer until it is over one. */
export type DragScene = (down: PointerEvent, scene: string, ghost: HTMLElement) => void;

/** The scenes as tiles, to be dragged into a track. */
export class SceneLibrary {
  readonly element = html`<div class="scene-library"></div>`;
  readonly #editor: Editor;
  readonly #drag: DragScene;
  readonly #from = new BuiltFrom();

  constructor(editor: Editor, drag: DragScene) {
    this.#editor = editor;
    this.#drag = drag;
  }

  draw(): void {
    const { state } = this.#editor.show;
    const scenes = clipScenes(state);
    if (this.#from.isOutdated(JSON.stringify(scenes.map(({ id, thumbnail }) => [id, thumbnail, nameOf(state, id)])))) morphChildren(this.element, scenes.map((scene) => this.#tile(scene)));
  }

  #tile(scene: Scene): HTMLElement {
    const { show, session } = this.#editor;
    const { name, picture } = tileContent(show.state, scene);
    const press = (event: PointerEvent) => {
      if (event.button !== 0 || !session.isEditable) return;
      const content = tileContent(show.state, scene);
      this.#drag(event, scene.id, html`<div class="scene-tile scene-library__ghost" style=${content.picture}>${content.name}</div>`);
    };
    return html`<div class="scene-tile scene-library__scene" style=${picture} title=${`${name.textContent}: drag it into a track`} onpointerdown=${press}>${name}</div>`;
  }
}
