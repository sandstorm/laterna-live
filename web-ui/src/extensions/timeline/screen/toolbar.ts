import type { Ease } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";
import { nameOf, sceneById } from "../../../core/scenes/scenes.ts";
import { timeText } from "../model/transport/time-text.ts";
import type { View } from "../editor/view-state.ts";
import { jumps } from "../model/values/keyframes.ts";
import { transport } from "../transport/transport.ts";
import "./toolbar.css";

const EASES: readonly (readonly [Ease, string, string])[] = [
  ["soft", "Soft", "from this keyframe to the next: slowly off, slowly there"],
  ["line", "Line", "from this keyframe to the next: evenly"],
  ["hold", "Hold", "stays as it is, and jumps at the next keyframe"],
  ["smooth", "Smooth", "a curve through the keyframes around"],
];

/** Another scale of the tracks: times `factor` (0: all of it in view); or the selected clip or song filling the view. */
export interface Zoom {
  by(factor: number): void;
  fitSelected(): void;
}

/** The row of buttons: what plays the open timeline, and what is done with the selected clip or keyframe. */
export class Toolbar {
  readonly #editor: Editor;
  readonly #transport = html`<div></div>`;
  readonly #buttons: ReturnType<typeof buttons>;
  readonly #eases: Map<Ease, HTMLButtonElement>;
  readonly #easeGroup: HTMLElement;
  readonly #marks = html`<span class="timeline-bar__marks"></span>`;
  readonly element: HTMLElement;
  #playing: { scene: string; sync(): void } | null = null;

  constructor(editor: Editor, zoom: Zoom) {
    this.#editor = editor;
    const made = (this.#buttons = buttons(editor, zoom));
    this.#eases = new Map(EASES.map(([ease, label, hint]) => [ease, button(label, hint, () => editor.ease(ease))]));
    this.#easeGroup = html`<div class="timeline-bar__eases">${[...this.#eases.values()]}</div>`;
    this.element = html`<div class="timeline-bar">
      ${this.#transport}${this.#marks}
      <span class="timeline-bar__gap"></span>
      ${this.#easeGroup}${made.camera}${made.values}${made.snap}${made.split}${made.remove}${made.undo}${made.redo}
      ${button("Zoom −", "Longer stretch", () => zoom.by(1 / 1.5))}${button("Zoom +", "Shorter stretch", () => zoom.by(1.5))}${button("Fit", "All of it", () => zoom.by(0))}${made.fitSelected}
    </div>`;
  }

  draw(): void {
    const { session, view } = this.#editor;
    const { scene, snaps, showsLanes } = view.now;
    this.element.hidden = !scene;
    if (!scene) return;
    this.#followScene(scene);
    this.syncTime();
    const made = this.#buttons;
    const canEdit = this.#editor.selectedSong ? this.#editor.canEditSongs : session.isEditable;
    made.snap.classList.toggle("timeline-bar__button--on", snaps);
    made.values.classList.toggle("timeline-bar__button--on", showsLanes);
    made.split.disabled = !canEdit;
    made.remove.disabled = !canEdit || !(this.#editor.selected || this.#editor.selectedSong || this.#editor.transitions.selected);
    made.undo.disabled = !session.canUndo;
    made.fitSelected.disabled = !(this.#editor.selected || this.#editor.selectedSong);
    made.redo.disabled = !session.canRedo;
    made.camera.hidden = !this.#editor.cameraKeys.clip;
    for (const each of made.camera.querySelectorAll("button")) each.disabled = !session.isEditable && each.dataset.edits === "true";
    this.#drawEases();
    this.#marks.textContent = marksText(view.now, (scene) => nameOf(this.#editor.show.state, scene));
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

/** The marks and the source of the Speed Editor's Source mode, in a line (empty: none). */
export function marksText({ marks, source }: View, nameOf: (scene: string) => string): string {
  const parts = [marks.in !== null && `In ${timeText(marks.in)}`, marks.out !== null && `Out ${timeText(marks.out)}`];
  if (source) parts.unshift(`Source ${nameOf(source.scene)}${source.preset ? ` · ${source.preset}` : ""}`);
  return parts.filter(Boolean).join(" · ");
}

function buttons(editor: Editor, zoom: Zoom) {
  return {
    values: button("Values", "the selected clip's keyframes, as lanes under its track (V)", () => editor.toggleLanes()),
    snap: button("Snap", "edges attract (N)", () => editor.toggleSnaps()),
    split: button("Split", "the clip or song in two at the playhead (S)", () => editor.split()),
    remove: button("Delete", "the selected keyframe, else the selected clip, song or dissolve (Delete)", () => editor.remove()),
    undo: button("Undo", "Cmd Z", () => editor.session.undo()),
    redo: button("Redo", "Shift Cmd Z", () => editor.session.redo()),
    fitSelected: button("Fit clip", "Selected clip (Z)", () => zoom.fitSelected()),
    camera: cameraButtons(editor),
  };
}

/** Key camera (K), the camera key before ([) and the next (]), the key at the playhead deleted (Shift K): for a clip with a 3D camera. */
function cameraButtons(editor: Editor): HTMLElement {
  const keys = editor.cameraKeys;
  const key = button("Key camera", "Camera key here (K)", () => keys.key());
  const remove = button("Unkey", "Delete camera key (⇧K)", () => keys.remove());
  key.dataset.edits = remove.dataset.edits = "true";
  return html`<div class="timeline-bar__camera">${button("◆◀", "Camera key before ([)", () => keys.go(-1))}${key}${button("▶◆", "Next camera key (])", () => keys.go(1))}${remove}</div>`;
}

function button(label: string, hint: string, act: () => void): HTMLButtonElement {
  return html<HTMLButtonElement>`<button class="timeline-bar__button" title=${hint} onclick=${act}>${label}</button>`;
}
