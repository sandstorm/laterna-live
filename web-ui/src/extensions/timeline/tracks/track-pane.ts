import type { TrackTarget } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";
import type { DragPoint } from "../model/dragging/clip-drag.ts";
import "./tracks.css";

/** How near the edge of the tracks they scroll along with what is dragged, and by how much (px). */
const EDGE = 28;
const EDGE_STEP = 14;

/** The tracks' frame: their names on the left, on the right what scrolls; and which moment and track a place on it is. */
export class TrackPane {
  readonly heads = html`<div class="tracks__heads"></div>`;
  readonly content = html`<div class="tracks__content"></div>`;
  readonly scroller = html`<div class="tracks__scroller">${this.content}</div>`;
  readonly element = html`<div class="tracks">${this.heads}${this.scroller}</div>`;
  readonly playhead = html`<div class="tracks__playhead"></div>`;
  readonly #line = html`<div class="tracks__snap" hidden></div>`;
  readonly #editor: Editor;
  /** Something is dragged: the rows stay where they are, and the tracks do not follow the playhead. */
  isDragging = false;

  constructor(editor: Editor) {
    this.#editor = editor;
  }

  get pixelsPerSecond(): number {
    return this.#editor.view.now.pixelsPerSecond;
  }

  /** What lies over the rows. */
  get overlays(): HTMLElement[] {
    return [this.#line, this.playhead];
  }

  px(seconds: number): string {
    return `${(seconds * this.pixelsPerSecond).toFixed(1)}px`;
  }

  timeAt(event: MouseEvent): number {
    return (event.clientX - this.content.getBoundingClientRect().left) / this.pixelsPerSecond;
  }

  /** The moment and the track under the pointer (beside the tracks: none). */
  pointAt(event: MouseEvent): DragPoint {
    return { time: this.timeAt(event), target: this.isOver(event) ? this.#targetAt(event.clientY) : undefined };
  }

  /** Whether the pointer is between the left and the right edge of what is seen. */
  isOver({ clientX }: MouseEvent): boolean {
    const { left, right } = this.scroller.getBoundingClientRect();
    return clientX >= left && clientX <= right;
  }

  /** Whether the pointer is over the tracks, whichever. */
  isOverTracks(event: MouseEvent): boolean {
    const { top, bottom } = this.scroller.getBoundingClientRect();
    return this.isOver(event) && event.clientY >= top && event.clientY <= bottom;
  }

  /** The edge at `time` that attracts what is dragged (null: none). */
  showLine(time: number | null): void {
    this.#line.hidden = time === null;
    if (time !== null) this.#line.style.transform = `translateX(${this.px(time)})`;
  }

  /** With the pointer at an edge the tracks scroll along. */
  scrollAtEdge({ clientX }: MouseEvent): void {
    const { left, right } = this.scroller.getBoundingClientRect();
    if (clientX > right - EDGE) this.scroller.scrollLeft += EDGE_STEP;
    else if (clientX > left && clientX < left + EDGE) this.scroller.scrollLeft -= EDGE_STEP;
  }

  #targetAt(y: number): TrackTarget | undefined {
    const lanes = [...this.content.querySelectorAll<HTMLElement>("[data-lane]")];
    const lane = lanes.find((each) => {
      const { top, bottom } = each.getBoundingClientRect();
      return y >= top && y < bottom;
    });
    return lane && this.#editor.targets[Number(lane.dataset.lane)];
  }
}
