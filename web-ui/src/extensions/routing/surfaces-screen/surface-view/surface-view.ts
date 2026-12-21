import { html, svg } from "../../../../hosts/dom/dom.ts";
import { angleTowards, cornerAt, CORNERS, movedTo, resizedTo, rounded, turnedTo, type Point, type Section, type Size } from "../geometry/section.ts";
import { linesOf, snapAngle, snapMoved, snapPoint, type Lines } from "../geometry/snap.ts";
import type { ShownSection } from "../shown-section.ts";
import { Gesture } from "../../gesture.ts";
import { SectionBox, type Grip } from "./section-box.ts";
import "./surface-view.css";

export interface SurfaceViewOptions {
  /** While it is dragged, and with every key. */
  onChange(key: string, section: Section): void;
  /** Let go: what came since is one step to undo. */
  onDone(): void;
}

/** What the view shows. */
export interface Surface {
  readonly size: Size;
  /** a picture of what is on program */
  readonly picture: string | null;
  readonly sections: readonly ShownSection[];
  readonly chosen: string | null;
  readonly snaps: boolean;
}

interface Drag {
  /** the finger (or mouse) that drags: another one on the surface does not move it */
  readonly pointer: number;
  readonly key: string;
  readonly grip: Grip;
  readonly from: Point;
  readonly section: Section;
  hasMoved: boolean;
}

/** How near something has to be to a line to snap to it, and how far a finger moves before it drags (page pixels). */
const NEAR = 9;
const SLOP = 3;
const NO_LINES: Lines = { x: [], y: [] };
const ARROWS: Readonly<Record<string, Point>> = { ArrowLeft: { x: -1, y: 0 }, ArrowRight: { x: 1, y: 0 }, ArrowUp: { x: 0, y: -1 }, ArrowDown: { x: 0, y: 1 } };

/** The surface with the sections of its outputs. The chosen one is moved, pulled at its corners and turned; a press here never
 *  chooses another: they overlap, and it would move the wrong display's picture. What no output shows is dark. */
export class SurfaceView {
  readonly #options: SurfaceViewOptions;
  readonly #picture = html<HTMLImageElement>`<img class="surface-view__picture" alt="" hidden>`;
  readonly #seen = svg<SVGPathElement>`<path fill="black"></path>`;
  readonly #shade = svg<SVGSVGElement>`<svg class="surface-view__shade" preserveAspectRatio="none">
    <mask id="unseen"><rect width="100%" height="100%" fill="white"></rect>${this.#seen}</mask>
    <rect class="surface-view__unseen" width="100%" height="100%" mask="url(#unseen)"></rect>
  </svg>`;
  readonly #guides = html`<div class="surface-view__guides"></div>`;
  readonly element = html`<div class="surface-view">${this.#picture}${this.#shade}${this.#guides}</div>`;
  readonly #boxes = new Map<string, SectionBox>();
  #surface: Surface = { size: { width: 1920, height: 1080 }, picture: null, sections: [], chosen: null, snaps: true };
  #drag: Drag | null = null;
  /** a drag that moved, or arrow keys held: one step to undo when it ends */
  readonly #gesture = new Gesture(() => {
    this.#drag = null;
    this.#showGuides(NO_LINES);
    this.#options.onDone();
  });

  constructor(options: SurfaceViewOptions) {
    this.#options = options;
    this.element.addEventListener("pointermove", (event) => this.#pull(event));
    for (const name of ["pointerup", "pointercancel"] as const) this.element.addEventListener(name, (event) => this.#letGo(event));
  }

  draw(surface: Surface): void {
    this.#surface = surface;
    const { size, picture, sections, chosen } = surface;
    this.element.style.setProperty("--aspect", String(size.width / size.height));
    this.#picture.hidden = !picture;
    if (picture && this.#picture.getAttribute("src") !== picture) this.#picture.src = picture;
    this.#shade.setAttribute("viewBox", `0 0 ${size.width} ${size.height}`);
    this.#seen.setAttribute("d", sections.map(({ section }) => outline(section)).join(""));
    this.#removeOthers(sections);
    for (const shown of sections) this.#boxOf(shown.key).draw(shown, size, shown.key === chosen);
  }

  #removeOthers(sections: readonly ShownSection[]): void {
    for (const [key, box] of this.#boxes) {
      if (sections.some((shown) => shown.key === key)) continue;
      box.element.remove();
      this.#boxes.delete(key);
    }
  }

  #boxOf(key: string): SectionBox {
    const known = this.#boxes.get(key);
    if (known) return known;
    const box = new SectionBox({ key, onGrab: (event, grip) => this.#grab(event, key, grip), onKey: (event) => this.#nudge(event, key), onKeyUp: (event) => { if (event.key in ARROWS) this.#gesture.ended(); } });
    this.#boxes.set(key, box);
    this.element.append(box.element);
    return box;
  }

  #grab(event: PointerEvent, key: string, grip: Grip): void {
    const shown = this.#sectionOf(key);
    if (!shown || this.#drag || key !== this.#surface.chosen) return;
    // (a handle is inside its section)
    event.stopPropagation();
    this.element.setPointerCapture(event.pointerId);
    this.#drag = { pointer: event.pointerId, key, grip, from: this.#at(event), section: shown.section, hasMoved: false };
  }

  #pull(event: PointerEvent): void {
    const drag = this.#drag;
    if (!drag || event.pointerId !== drag.pointer) return;
    const at = this.#at(event);
    const way = { x: at.x - drag.from.x, y: at.y - drag.from.y };
    if (!drag.hasMoved && Math.hypot(way.x, way.y) < SLOP * this.#pixelsPerPixel) return;
    drag.hasMoved = true;
    this.#gesture.began();
    const { to, on } = this.#pulled(drag, at, way);
    this.#showGuides(on);
    this.#options.onChange(drag.key, rounded(to));
  }

  #pulled({ key, grip, section }: Drag, at: Point, way: Point): { to: Section; on: Lines } {
    const { size, sections, snaps } = this.#surface;
    const near = NEAR * this.#pixelsPerPixel;
    const lines = snaps ? linesOf(size, sections.filter((other) => other.key !== key).map((other) => other.section)) : NO_LINES;
    if (grip === "turn") {
      const degrees = angleTowards(section, at);
      return { to: turnedTo(section, snaps ? snapAngle(degrees) : degrees), on: NO_LINES };
    }
    if (grip === "all") return snapMoved(movedTo(section, { x: section.x + way.x, y: section.y + way.y }, size), lines, { surface: size, near });
    const corner = cornerAt(section, grip);
    const { to, on } = snapPoint({ x: corner.x + way.x, y: corner.y + way.y }, lines, near);
    return { to: resizedTo(section, grip, to), on };
  }

  #letGo(event: PointerEvent): void {
    const drag = this.#drag;
    if (drag && event.pointerId !== drag.pointer) return;
    this.#drag = null;
    this.#showGuides(NO_LINES);
    this.#gesture.ended();
  }

  /** The arrow keys move it by a pixel, with Shift by ten. */
  #nudge(event: KeyboardEvent, key: string): void {
    const way = ARROWS[event.key];
    const shown = this.#sectionOf(key);
    if (!way || !shown) return;
    event.preventDefault();
    this.#gesture.began();
    const { section } = shown;
    const step = event.shiftKey ? 10 : 1;
    this.#options.onChange(key, movedTo(section, { x: section.x + way.x * step, y: section.y + way.y * step }, this.#surface.size));
  }

  #sectionOf(key: string): ShownSection | undefined {
    return this.#surface.sections.find((shown) => shown.key === key);
  }

  /** The surface's pixels under one of the page's. */
  get #pixelsPerPixel(): number {
    return this.#surface.size.width / (this.element.clientWidth || 1);
  }

  #at(event: PointerEvent): Point {
    const { left, top } = this.element.getBoundingClientRect();
    return { x: (event.clientX - left) * this.#pixelsPerPixel, y: (event.clientY - top) * this.#pixelsPerPixel };
  }

  /** The lines it snapped to. */
  #showGuides({ x, y }: Lines): void {
    const { width, height } = this.#surface.size;
    this.#guides.replaceChildren(
      ...x.map((line) => html`<i class="surface-view__guide surface-view__guide--upright" style=${{ left: `${(line / width) * 100}%` }}></i>`),
      ...y.map((line) => html`<i class="surface-view__guide surface-view__guide--level" style=${{ top: `${(line / height) * 100}%` }}></i>`),
    );
  }
}

function outline(section: Section): string {
  return `M${CORNERS.map((corner) => cornerAt(section, corner)).map(({ x, y }) => `${x.toFixed(1)} ${y.toFixed(1)}`).join("L")}Z`;
}
