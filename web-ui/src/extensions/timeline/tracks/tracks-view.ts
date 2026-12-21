import type { TrackTarget } from "../../../generated/index.ts";
import { nameOf } from "../../../core/scenes/scenes.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import { BuiltFrom } from "../built-from.ts";
import type { Editor } from "../editor/editor.ts";
import { addScene } from "../library/add-scene.ts";
import type { DragScene } from "../library/scene-library.ts";
import { clipsOn, endOfAll, sameTarget, targetName } from "../model/tracks/tracks.ts";
import { ValueLanes } from "../value-lanes/value-lanes.ts";
import { clipBox } from "./clip-box.ts";
import { ruler } from "./ruler.ts";
import { TrackGestures } from "./track-gestures.ts";
import { TrackPane } from "./track-pane.ts";
import { followZoomGestures } from "./zoom-gestures.ts";

/** The most pixels a second gets. */
const LARGEST_SCALE = 400;

/** The tracks: per ME its keys and its background, the clips on them, the ruler above; under the selected clip's track its keyframes. */
export class TracksView {
  readonly #editor: Editor;
  readonly #window: AppWindow;
  readonly #pane: TrackPane;
  readonly #lanes: ValueLanes;
  readonly #gestures: TrackGestures;
  readonly #from = new BuiltFrom();
  /** The track with the lanes under it (it stays while a clip is dragged to another one). */
  #laneTarget: TrackTarget | null = null;

  constructor(editor: Editor, window: AppWindow) {
    this.#editor = editor;
    this.#window = window;
    this.#pane = new TrackPane(editor);
    this.#lanes = new ValueLanes(editor, this.#pane);
    this.#gestures = new TrackGestures({ editor, window, pane: this.#pane, lanes: this.#lanes });
    followZoomGestures(this.#pane.scroller, {
      scale: () => this.#pane.pixelsPerSecond,
      zoomTo: (scale, x) => this.#zoomTo(scale, x),
    });
  }

  get element(): HTMLElement {
    return this.#pane.element;
  }

  readonly dragScene: DragScene = (down, scene, ghost) => this.#gestures.dragScene(down, scene, ghost);

  draw(): void {
    const { show, session, view, targets, selected } = this.#editor;
    if (!this.#pane.isDragging) this.#laneTarget = view.now.showsLanes && selected ? selected.target : null;
    const seconds = this.#seconds();
    const scenes = JSON.stringify(show.state.show.scenes.map(({ id, thumbnail, params }) => [id, thumbnail, nameOf(show.state, id), params.length]));
    if (this.#from.isOutdated(session.timeline, view.now, this.#laneTarget, JSON.stringify(targets), session.isEditable, scenes, seconds)) this.#build(targets, seconds);
    this.movePlayhead();
  }

  /** The playhead where the timeline is; while it plays the tracks scroll along. */
  movePlayhead(): void {
    const { playhead, session } = this.#editor;
    const x = playhead * this.#pane.pixelsPerSecond;
    this.#pane.playhead.style.transform = `translateX(${x.toFixed(1)}px)`;
    this.#lanes.sync();
    if (!session.state?.playing || this.#pane.isDragging) return;
    const { scrollLeft, clientWidth } = this.#pane.scroller;
    if (x < scrollLeft || x > scrollLeft + clientWidth * 0.85) this.#pane.scroller.scrollLeft = x - clientWidth * 0.15;
  }

  /** The scale times `factor` (0: all of it in view); the middle stays. */
  zoom(factor: number): void {
    this.#zoomTo(this.#pane.pixelsPerSecond * factor, this.#pane.scroller.clientWidth / 2);
  }

  /** The moment at `x` (px in the window of the tracks) stays there. */
  #zoomTo(scale: number, x: number): void {
    const { scroller, pixelsPerSecond } = this.#pane;
    const at = (scroller.scrollLeft + x) / pixelsPerSecond;
    const smallest = (scroller.clientWidth || 900) / this.#lengthOfAll();
    this.#editor.view.change({ pixelsPerSecond: Math.min(LARGEST_SCALE, Math.max(smallest, scale)) });
    scroller.scrollLeft = at * this.#pane.pixelsPerSecond - x;
  }

  #build(targets: TrackTarget[], seconds: number): void {
    const { heads, content } = this.#pane;
    const lanesAt = this.#laneTarget ? targets.findIndex((target) => sameTarget(target, this.#laneTarget!)) : -1;
    const lanes = lanesAt < 0 ? { heads: [], lanes: [] } : this.#lanes.build();
    heads.replaceChildren(html`<div class="tracks__ruler"></div>`, ...targets.flatMap((target, k) => [this.#head(target), ...(k === lanesAt ? lanes.heads : [])]));
    content.style.width = this.#pane.px(seconds);
    const rows = targets.flatMap((target, k) => [this.#lane(target, k), ...(k === lanesAt ? lanes.lanes : [])]);
    content.replaceChildren(ruler(seconds, this.#pane.pixelsPerSecond), ...rows, ...this.#pane.overlays);
  }

  #head(target: TrackTarget): HTMLElement {
    const { session } = this.#editor;
    const add = html<HTMLButtonElement>`<button class="tracks__add" title="a scene at the playhead" aria-label=${`add to ${targetName(target)}`} disabled=${!session.isEditable}
      onclick=${() => addScene(this.#editor, this.#window, { anchor: add, target, time: this.#editor.playhead })}>+</button>`;
    return html`<div class=${classes("tracks__head", target.dsk !== undefined && "tracks__head--key")}><span class="tracks__name" title=${targetName(target)}>${targetName(target)}</span>${add}</div>`;
  }

  #lane(target: TrackTarget, k: number): HTMLElement {
    const { show, session, view } = this.#editor;
    const look = { isLocked: !session.isEditable, px: (seconds: number) => this.#pane.px(seconds) };
    const clips = session.timeline ? clipsOn(session.timeline, target) : [];
    return html`<div class=${classes("tracks__lane", target.dsk !== undefined && "tracks__lane--key")} data-lane=${k}>
      ${clips.map((clip) => clipBox(show.state, clip, { ...look, isSelected: clip.id === view.now.clip }))}
    </div>`;
  }

  /** How long the tracks are drawn: there is always room after the last clip, after the playhead, and to the edge of the window. */
  #seconds(): number {
    const seen = this.#pane.scroller.clientWidth / this.#pane.pixelsPerSecond;
    const played = Math.ceil((this.#editor.playhead + 20) / 60) * 60;
    return Math.max(this.#lengthOfAll(), played, seen);
  }

  #lengthOfAll(): number {
    const { timeline } = this.#editor.session;
    return Math.max(60, timeline ? endOfAll(timeline) + 30 : 0);
  }
}
