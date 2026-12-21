import { html } from "../../hosts/dom/dom.ts";
import { movedScenes, placed, samePlace, type Move, type Place, type Slots } from "./model/slots.ts";
import "./tile-drag.css";

/** From here on (px) it is a drag; less is a tap. */
const DRAG_FROM = 8;

/** What is dragged, and what becomes of it. */
export interface TileDragOptions {
  /** the screen: it scrolls, and has the banks' tiles (`data-bank`, `data-column`) and the scenes below */
  readonly screen: HTMLElement;
  readonly stock: HTMLElement;
  readonly slots: Slots;
  readonly id: string;
  /** null: from the scenes below */
  readonly from: Place | null;
  tapped(): void;
  dropped(move: Move): void;
  /** Let go, whatever came of it: the tiles were moved about. */
  ended(): void;
}

/** A bank's place as it was when the drag began: the tiles move about, the places do not. */
interface PlaceOnPage extends Place {
  readonly tile: HTMLElement;
  readonly rect: DOMRect;
}

/** Where a drop goes: a place, null (out, to the scenes below), undefined (nowhere: all stays as it was). */
type Target = Place | null | undefined;

/** A scene's tile in hand: over a bank the others make room, as on a phone's home screen. It follows its pointer until that
 *  is let go. */
export class TileDrag {
  readonly #options: TileDragOptions;
  readonly #tile: HTMLElement;
  readonly #start: PointerEvent;
  readonly #startRect: DOMRect;
  readonly #startScroll: number;
  readonly #places: readonly PlaceOnPage[];
  readonly #hole = html`<div class="tile-hole" hidden></div>`;
  readonly #listening = new AbortController();
  /** the tile under the pointer; null: not moved far enough yet */
  #ghost: HTMLElement | null = null;
  #target: Target;

  /** `event`: the press on the tile. */
  constructor(event: PointerEvent, options: TileDragOptions) {
    event.preventDefault();
    this.#options = options;
    this.#start = event;
    this.#tile = event.currentTarget as HTMLElement;
    this.#startRect = this.#tile.getBoundingClientRect();
    this.#startScroll = options.screen.scrollTop;
    this.#places = [...options.screen.querySelectorAll<HTMLElement>("[data-bank]")].map((tile) => ({
      tile, bank: Number(tile.dataset.bank), column: Number(tile.dataset.column), rect: tile.getBoundingClientRect(),
    }));
    const follow = (type: "pointermove" | "pointerup" | "pointercancel", act: (event: PointerEvent) => void) =>
      document.addEventListener(type, (each) => each.pointerId === event.pointerId && act(each), { signal: this.#listening.signal });
    follow("pointermove", (each) => this.#move(each));
    follow("pointerup", () => this.#end(true));
    follow("pointercancel", () => this.#end(false));
  }

  #move(pointer: PointerEvent): void {
    const [dx, dy] = [pointer.clientX - this.#start.clientX, pointer.clientY - this.#start.clientY];
    if (!this.#ghost && Math.hypot(dx, dy) < DRAG_FROM) return;
    this.#ghost ??= this.#lift();
    Object.assign(this.#ghost.style, { left: `${this.#startRect.left + dx}px`, top: `${this.#startRect.top + dy}px` });
    const target = this.#targetAt(pointer);
    if (samePlace(target, this.#target)) return;
    this.#target = target;
    this.#preview();
  }

  #lift(): HTMLElement {
    const ghost = this.#tile.cloneNode(true) as HTMLElement;
    ghost.classList.add("tile--ghost");
    ghost.style.width = `${this.#startRect.width}px`;
    document.body.append(this.#hole, ghost);
    document.body.classList.add("dragging-tile");
    return ghost;
  }

  #end(letGo: boolean): void {
    this.#listening.abort();
    document.body.classList.remove("dragging-tile");
    this.#options.stock.classList.remove("arrange__stock--over");
    this.#ghost?.remove();
    this.#hole.remove();
    const { id, from } = this.#options;
    if (letGo && !this.#ghost) this.#options.tapped();
    if (letGo && this.#ghost && this.#target !== undefined) this.#options.dropped({ id, from, to: this.#target });
    this.#options.ended();
  }

  /** How far the screen was scrolled since the drag began. */
  #scrolled(): number {
    return this.#options.screen.scrollTop - this.#startScroll;
  }

  #targetAt({ clientX: x, clientY }: PointerEvent): Target {
    const y = clientY + this.#scrolled();
    const [first, last] = [this.#places[0].rect, this.#places.at(-1)!.rect];
    if (y >= first.top - 8 && y <= last.bottom + 4 && x >= first.left - 8 && x <= last.right + 8) return this.#nearestPlace(x, y);
    const below = this.#options.stock.getBoundingClientRect();
    const isOverStock = x >= below.left && x <= below.right && clientY >= below.top && clientY <= below.bottom;
    return this.#options.from && isOverStock ? null : undefined;
  }

  /** (the rows count thrice) */
  #nearestPlace(x: number, y: number): Place {
    const distance = ({ rect }: PlaceOnPage) => Math.hypot(x - (rect.left + rect.right) / 2, 3 * (y - (rect.top + rect.bottom) / 2));
    const { bank, column } = this.#places.reduce((best, place) => (distance(place) < distance(best) ? place : best));
    return { bank, column };
  }

  /** Shows what a drop here would make of it: the hole where it goes, every other tile moved to its place. */
  #preview(): void {
    const { slots, id, from, stock } = this.#options;
    const to = this.#target;
    const move = { id, from, to: to ?? null };
    const after = to === undefined ? slots : placed(slots, move);
    stock.classList.toggle("arrange__stock--over", to === null);
    this.#showHole(after && to ? this.#onPage(to).rect : null);
    if (from) this.#onPage(from).tile.style.opacity = to === undefined ? "" : "0";
    for (const moved of movedScenes(slots, after ?? slots, after ? move : { ...move, to: null })) this.#shift(moved.from, moved.to);
  }

  #showHole(rect: DOMRect | null): void {
    this.#hole.hidden = !rect;
    if (rect) Object.assign(this.#hole.style, { left: `${rect.left}px`, top: `${rect.top - this.#scrolled()}px`, width: `${rect.width}px`, height: `${rect.height}px` });
  }

  #shift(from: Place, to: Place | null): void {
    const { tile, rect } = this.#onPage(from);
    const goal = to && this.#onPage(to).rect;
    tile.style.transform = goal ? `translate(${goal.left - rect.left}px, ${goal.top - rect.top}px)` : "";
  }

  #onPage(at: Place): PlaceOnPage {
    return this.#places.find((place) => samePlace(place, at))!;
  }
}
