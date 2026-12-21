import type { Ease } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";
import { sceneById } from "../../../core/scenes/scenes.ts";
import { jumps } from "../model/values/keyframes.ts";
import { transport } from "../transport/transport.ts";
import "./toolbar.css";

const EASES: readonly (readonly [Ease, string, string])[] = [
  ["soft", "Soft", "from this keyframe to the next: slowly off, slowly there"],
  ["line", "Line", "from this keyframe to the next: evenly"],
  ["hold", "Hold", "stays as it is, and jumps at the next keyframe"],
];

/** What another scale of the tracks is asked for with: times this (0: all of it in view). */
export type Zoom = (factor: number) => void;

/** The row of buttons: what plays the open timeline, PVW, and what is done with the selected clip or keyframe. */
export class Toolbar {
  readonly #editor: Editor;
  readonly #transport = html`<div></div>`;
  readonly #buttons: ReturnType<typeof buttons>;
  readonly #eases: Map<Ease, HTMLButtonElement>;
  readonly #easeGroup: HTMLElement;
  readonly element: HTMLElement;
  #playing: { scene: string; sync(): void } | null = null;

  constructor(editor: Editor, zoom: Zoom) {
    this.#editor = editor;
    const made = (this.#buttons = buttons(editor));
    this.#eases = new Map(EASES.map(([ease, label, hint]) => [ease, button(label, hint, () => editor.ease(ease))]));
    this.#easeGroup = html`<div class="timeline-bar__eases">${[...this.#eases.values()]}</div>`;
    this.element = html`<div class="timeline-bar">
      ${this.#transport}<div class="timeline-bar__buses">${made.cue}</div>
      <span class="timeline-bar__gap"></span>
      ${this.#easeGroup}${made.values}${made.snap}${made.split}${made.remove}${made.undo}${made.redo}
      ${button("−", "a longer stretch in view", () => zoom(1 / 1.5))}${button("+", "a shorter stretch in view", () => zoom(1.5))}${button("Fit", "all of it in view", () => zoom(0))}
    </div>`;
  }

  draw(): void {
    const { show, session, view } = this.#editor;
    const { scene, snaps, showsLanes } = view.now;
    this.element.hidden = !scene;
    if (!scene) return;
    this.#followScene(scene);
    this.syncTime();
    const made = this.#buttons;
    const canEdit = this.#editor.selectedSong ? this.#editor.canEditSongs : session.isEditable;
    made.cue.classList.toggle("timeline-bar__button--cued", show.state.live.mes.some((me) => me.preview?.scene === scene));
    made.snap.classList.toggle("timeline-bar__button--on", snaps);
    made.values.classList.toggle("timeline-bar__button--on", showsLanes);
    made.split.disabled = !canEdit;
    made.remove.disabled = !canEdit || !(this.#editor.selected || this.#editor.selectedSong);
    made.undo.disabled = !session.canUndo;
    made.redo.disabled = !session.canRedo;
    this.#drawEases();
  }

  /** The position, between two states too. */
  syncTime(): void {
    this.#playing?.sync();
  }

  #followScene(scene: string): void {
    if (this.#playing?.scene === scene) return;
    const { element, sync } = transport(this.#editor.player, scene);
    this.#playing = { scene, sync };
    this.#transport.replaceChildren(element);
  }

  /** The way from the selected keyframe to the next one: shown while there is one. A value that only jumps has no other way. */
  #drawEases(): void {
    const { selectedKeyframe: keyframe, selected, session, show, view } = this.#editor;
    this.#easeGroup.hidden = !keyframe;
    if (!keyframe || !selected) return;
    const param = sceneById(show.state, selected.clip.scene)?.params.find(({ name }) => name === view.now.keyframe?.name);
    const onlyJumps = !param || jumps(param);
    for (const [ease, each] of this.#eases) {
      each.disabled = onlyJumps || !session.isEditable;
      each.classList.toggle("timeline-bar__button--on", ease === (onlyJumps ? "hold" : keyframe.ease));
    }
  }
}

function buttons(editor: Editor) {
  return {
    cue: button("PVW", "on the preview of its MEs", () => editor.cue()),
    values: button("Values", "the selected clip's keyframes, as lanes under its track (V)", () => editor.toggleLanes()),
    snap: button("Snap", "edges attract (N)", () => editor.toggleSnaps()),
    split: button("Split", "the clip or song in two at the playhead (S)", () => editor.split()),
    remove: button("Delete", "the selected keyframe, else the selected clip or song (Delete)", () => editor.remove()),
    undo: button("Undo", "Cmd Z", () => editor.session.undo()),
    redo: button("Redo", "Shift Cmd Z", () => editor.session.redo()),
  };
}

function button(label: string, hint: string, act: () => void): HTMLButtonElement {
  return html<HTMLButtonElement>`<button class="timeline-bar__button" title=${hint} onclick=${act}>${label}</button>`;
}
