import type { Clip, Param, Scene, TrackTarget } from "../../../generated/index.ts";
import { nameOf, sceneById } from "../../../core/scenes/scenes.ts";
import type { Control, Controls } from "../../../hosts/controls/controls.ts";
import { html } from "../../../hosts/dom/dom.ts";
import { holdButton } from "../../../hosts/widgets/widgets.ts";
import type { Editor } from "../editor/editor.ts";
import { targetName } from "../model/tracks/tracks.ts";
import { setsItself, storingPreset } from "../model/values/clip-values.ts";
import { ClipTarget } from "./clip-target.ts";
import { keyframeNav } from "./keyframe-nav.ts";
import "./clip-strip.css";

const PRESET_SLOTS = 14;
/** Of an ME the show does not have. */
const USUAL_SIZE = [1920, 1080] as const;

/** The selected clip: every value of its scene at the playhead with its keyframe buttons, and the timeline's presets of the scene
 *  (tap: the clip follows it, hold: store). */
export class ClipStrip {
  readonly element = html`<div class="clip-strip"></div>`;
  readonly #editor: Editor;
  readonly #controls: Controls;
  #builtFrom = "";
  #target: ClipTarget | null = null;
  #values: { control: Control; nav: { sync(): void } }[] = [];
  #presets: HTMLButtonElement[] = [];

  readonly #extra: HTMLElement | null;

  /** `extra`: in the head, beside the presets (the 3D view's button). */
  constructor(editor: Editor, controls: Controls, extra: HTMLElement | null = null) {
    this.#editor = editor;
    this.#controls = controls;
    this.#extra = extra;
  }

  draw(): void {
    const { selected, show } = this.#editor;
    this.element.hidden = !!this.#editor.selectedSong;
    if (!selected) return this.#say("");
    const { clip, target } = selected;
    const scene = sceneById(show.state, clip.scene);
    if (!scene) return this.#say(`${clip.scene} is not in the show any more.`);
    this.#build(clip, target, scene);
    this.#sync(clip);
  }

  /** Makes the controls again: there are more kinds of them. */
  forget(): void {
    this.#builtFrom = "";
  }

  #say(note: string): void {
    this.#target?.release();
    this.#target = null;
    this.#values = this.#presets = [];
    this.#builtFrom = "";
    if (this.element.textContent !== note) this.element.replaceChildren(html`<p class="clip-strip__note">${note}</p>`);
  }

  #build(clip: Clip, target: TrackTarget, scene: Scene): void {
    if (this.#target?.isHeld && this.#target.isShown()) return;
    const { show, view } = this.#editor;
    const size = show.state.live.mes.find((me) => me.name === target.me)?.size ?? USUAL_SIZE;
    const from = JSON.stringify([view.now.scene, clip.id, target, scene.id, scene.params, scene.paramsKnown, scene.images, nameOf(show.state, scene.id), size]);
    if (from === this.#builtFrom) return;
    this.#target?.release();
    this.#builtFrom = from;
    const controlled = (this.#target = new ClipTarget(this.#editor, clip.id, { scene, size }));
    const params = scene.params.filter((param) => param.kind !== "event");
    this.#presets = Array.from({ length: PRESET_SLOTS }, (_, k) => this.#preset(controlled, params, k + 1));
    // (a 3D camera: one pad for its eight values, its keys by "Key camera")
    const camera = this.#controls.createCamera(scene, controlled);
    const own = params.filter((param) => !camera?.names.has(param.name));
    this.#values = [...(camera ? [{ control: camera.control, nav: { sync: () => {} } }] : []), ...own.flatMap((param) => this.#value(controlled, param))];
    this.element.replaceChildren(
      html`<div class="clip-strip__head">
        <div class="clip-strip__title">${nameOf(show.state, scene.id)}<span class="clip-strip__kind">clip on ${targetName(target)}</span></div>
        <div class="clip-strip__presets">${this.#extra}${this.#presets}</div>
      </div>`,
      html`<div class="controls clip-strip__values">${this.#values.map(({ control }) => control.element)}</div>`,
      ...(params.length ? [] : [html`<p class="clip-strip__note">${whyEmpty(scene)}</p>`]),
    );
  }

  #value(target: ClipTarget, param: Param): { control: Control; nav: { sync(): void } }[] {
    const control = this.#controls.create(param, target);
    if (!control) return [];
    const nav = keyframeNav(this.#editor, target, param);
    control.element.append(nav.element);
    return [{ control, nav }];
  }

  #preset(target: ClipTarget, params: Param[], slot: number): HTMLButtonElement {
    const { session } = this.#editor;
    const follow = () => {
      if (session.timeline?.presets[target.scene.id]?.[slot]) target.change((clip) => ({ ...clip, preset: slot, values: {} }));
    };
    const store = () => {
      const { at } = target;
      session.change((now) => storingPreset(now, target.clipId, { slot, params, at }));
    };
    const button = holdButton(String(slot), { tap: follow, hold: store });
    button.title = "tap: the clip follows it · hold: store";
    return button;
  }

  #sync(clip: Clip): void {
    const { session } = this.#editor;
    this.element.classList.toggle("clip-strip--locked", !session.isEditable);
    for (const { control, nav } of this.#values) {
      control.sync();
      nav.sync();
      control.element.classList.toggle("clip-strip__value--own", setsItself(clip, control.param.name));
    }
    const stored = session.timeline?.presets[clip.scene] ?? {};
    this.#presets.forEach((button, k) => {
      button.classList.toggle("hold-button--full", !!stored[k + 1]);
      button.classList.toggle("clip-strip__preset--followed", clip.preset === k + 1 && !!stored[k + 1]);
    });
  }
}

function whyEmpty(scene: Scene): string {
  return scene.paramsKnown ? "This scene has nothing to set." : "Its controls show here once it has run (cue it in Live, or play the timeline over it).";
}
