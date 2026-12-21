import type { Scene, TrackTarget } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import type { Editor } from "../editor/editor.ts";
import { withNewClip } from "../model/dragging/clip-drag.ts";
import { freshId } from "../model/tracks/placing.ts";
import { clipScenes, sceneToAdd, tileContent } from "./scene-tile.ts";
import "./add-scene.css";

/** Where a new clip goes: at `time` on `target`. The list of scenes opens at `anchor`, at the pointer (`x`) if there is one. */
export interface AddPlace {
  readonly anchor: HTMLElement;
  readonly target: TrackTarget;
  readonly time: number;
  readonly x?: number;
}

/** Between the list and the edge of the page (px). */
const MARGIN = 8;

/** Opens the list of scenes, each with its presets: the one chosen becomes a clip. */
export function addScene(editor: Editor, window: AppWindow, { anchor, target, time, x }: AddPlace): void {
  const { session, show, view } = editor;
  const { timeline } = session;
  if (!timeline) return;
  const choose = (scene: string, preset?: number) => {
    window.closeFlyout();
    const now = session.timeline;
    if (!now) return;
    const id = freshId(now);
    const wanted = sceneToAdd(show.state, scene, preset);
    session.change((before) => withNewClip(before, id, wanted, { time, target }));
    view.select(id);
  };
  const row = (scene: Scene) => {
    const { name, picture } = tileContent(show.state, scene);
    const slots = Object.keys(timeline.presets[scene.id] ?? sceneToAdd(show.state, scene.id).presets).map(Number);
    return html`<div class="add-scene">
      <button class="scene-tile add-scene__scene" style=${picture} onclick=${() => choose(scene.id)}>${name}</button>
      ${slots.map((slot) => html`<button class="add-scene__preset" onclick=${() => choose(scene.id, slot)} aria-label=${`${name.textContent} preset ${slot}`}>${slot}</button>`)}
    </div>`;
  };
  placeAt(window.openFlyout(anchor, html`<div><h4>Scene, and its presets</h4>${fittingFirst(clipScenes(show.state), target).map(row)}</div>`), x);
}

/** The flyout at the pointer (`x`: px from the left of the page), as far as it fits there. */
export function placeAt(flyout: ReturnType<AppWindow["openFlyout"]>, x: number | undefined): void {
  if (!flyout || x === undefined) return;
  flyout.element.style.left = `${Math.max(MARGIN, Math.min(innerWidth - flyout.element.offsetWidth - MARGIN, x))}px`;
}

/** On a key track the keys first, on a background the others. */
function fittingFirst(scenes: Scene[], target: TrackTarget): Scene[] {
  const fits = (scene: Scene) => (scene.look.role === "key") === (target.dsk !== undefined);
  return [...scenes.filter(fits), ...scenes.filter((scene) => !fits(scene))];
}
