import type { Clip, Keyframe, Param, ParamValue } from "../../../generated/index.ts";
import { sceneById } from "../../../core/scenes/scenes.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";
import { rangeOf, type Range } from "../model/values/ranges.ts";
import { isInside, keyframesOf } from "../model/values/keyframes.ts";
import { valueOf } from "../model/values/clip-values.ts";
import type { TrackPane } from "../tracks/track-pane.ts";
import { bandOf, curve, EDGE, HEIGHT, heightOf } from "./value-drawing.ts";
import { textOf } from "./value-text.ts";
import "./value-lanes.css";

/** The lanes under the selected clip's track: one per value that has keyframes, with its way through the clip and its keyframes as
 *  points to drag. A number is a curve, anything else a band that shows the value. */
export class ValueLanes {
  readonly #editor: Editor;
  readonly #pane: TrackPane;
  /** The ranges of the numbers drawn (they stay while a point is dragged: it is where the pointer is). */
  #ranges = new Map<string, Range>();
  #shown: { param: Param; text: HTMLElement }[] = [];

  constructor(editor: Editor, pane: TrackPane) {
    this.#editor = editor;
    this.#pane = pane;
  }

  build(): { heads: HTMLElement[]; lanes: HTMLElement[] } {
    const clip = this.#editor.selected?.clip;
    if (!clip) return { heads: [], lanes: [] };
    const params = (sceneById(this.#editor.show.state, clip.scene)?.params ?? []).filter(({ name }) => keyframesOf(clip, name).length);
    this.#follow(clip, params);
    this.#shown = params.map((param) => ({ param, text: html`<span class="value-lane__value"></span>` }));
    if (!params.length) return { heads: [html`<div class="value-lane value-lane--empty"></div>`], lanes: [emptyLane()] };
    const heads = this.#shown.map(({ param, text }) => html`<div class="value-lane value-lane--head"><span class="value-lane__name" title=${param.label}>${param.label}</span>${text}</div>`);
    return { heads, lanes: params.map((param) => html`<div class="value-lane">${this.#box(clip, param)}</div>`) };
  }

  /** The values at the playhead. */
  sync(): void {
    const { selected, session, playhead } = this.#editor;
    if (!selected || !session.timeline) return;
    const at = Math.min(selected.clip.length, Math.max(0, playhead - selected.clip.start));
    for (const { param, text } of this.#shown) text.textContent = textOf(param, valueOf(session.timeline, selected.clip, param, at));
  }

  /** What the value of `keyframe`, pressed at `fromY`, is with the pointer at `y`; undefined: it is no number, and stays. */
  valueDrag(name: string, keyframe: Keyframe | undefined, fromY: number): (y: number) => ParamValue | undefined {
    const range = this.#ranges.get(name);
    const from = keyframe?.value;
    if (!range || typeof from !== "number") return () => undefined;
    const perPixel = (range.max - range.min) / (HEIGHT - 2 * EDGE);
    return (y) => {
      const value = from + (fromY - y) * perPixel;
      return range.isFixed ? Math.min(range.max, Math.max(range.min, value)) : value;
    };
  }

  #follow(clip: Clip, params: Param[]): void {
    if (this.#pane.isDragging) return;
    this.#ranges = new Map(params.flatMap((param) => (param.kind === "float" ? [[param.name, rangeOf(param, keyframesOf(clip, param.name))] as const] : [])));
  }

  #box(clip: Clip, param: Param): HTMLElement {
    const keyframes = keyframesOf(clip, param.name);
    const range = this.#ranges.get(param.name);
    const width = clip.length * this.#pane.pixelsPerSecond;
    const drawing = range ? curve({ keyframes, length: clip.length, range, width }) : bandOf(param, { keyframes, length: clip.length, width });
    const points = keyframes.filter(({ at }) => isInside(clip, at)).map((keyframe) => this.#point(param, keyframe, range));
    return html`<div class="value-lane__box" data-value=${param.name} title="double click: a keyframe" style=${{ left: this.#pane.px(clip.start), width: `${width.toFixed(1)}px` }}>${drawing}${points}</div>`;
  }

  #point(param: Param, { at, value }: Keyframe, range: Range | undefined): HTMLElement {
    const { keyframe: selected } = this.#editor.view.now;
    const isSelected = selected?.name === param.name && Math.abs(selected.at - at) < 0.001;
    const top = range ? heightOf(Number(value), range) : HEIGHT / 2;
    return html`<i class=${classes("value-lane__point", isSelected && "value-lane__point--selected")} data-point=${at} title=${textOf(param, value)} style=${{ left: this.#pane.px(at), top: `${top.toFixed(1)}px` }}></i>`;
  }
}

function emptyLane(): HTMLElement {
  return html`<div class="value-lane value-lane--empty"><span class="value-lane__note">No keyframes yet: set one with ◆ under a value.</span></div>`;
}
