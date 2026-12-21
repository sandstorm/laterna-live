import { EventEmitter, type Event } from "../../core/event-emitter/event-emitter.ts";
import { html } from "../dom/dom.ts";

/** What is not needed all the time, over the page beside its button. */
export interface Flyout {
  readonly element: HTMLElement;
  readonly onDidClose: Event<void>;
  /** Puts it under its button, above it, or wherever it fits: after its content changed its size. */
  place(): void;
  close(): void;
}

/** How far it stays from the edges of the page (px). */
const MARGIN = 8;
/** Between it and its button (px). */
const GAP = 6;

/** The flyouts of a page: one at a time. A tap beside it closes it (and does what it does). */
export class Flyouts {
  #open: { flyout: Flyout; anchor: HTMLElement; closed: EventEmitter<void> } | null = null;

  constructor() {
    document.addEventListener("pointerdown", (event) => this.#onPress(event.target as Element), true);
    document.addEventListener("keydown", (event) => this.#onKey(event), true);
  }

  get isOpen(): boolean {
    return this.#open !== null;
  }

  open(anchor: HTMLElement, content: Node): Flyout | null {
    const again = this.#open?.anchor === anchor;
    this.close();
    if (again) return null;
    // (where the button is now: a view drawn again puts another one in its place)
    const at = anchor.getBoundingClientRect();
    const element = html`<div class="flyout">${content}</div>`;
    const closed = new EventEmitter<void>();
    const flyout = { element, onDidClose: closed.event, place: () => place(element, at), close: () => this.#open?.flyout === flyout && this.close() };
    this.#open = { flyout, anchor, closed };
    anchor.classList.add("opens--open");
    document.body.append(element);
    flyout.place();
    return flyout;
  }

  close(): void {
    const open = this.#open;
    if (!open) return;
    this.#open = null;
    open.anchor.classList.remove("opens--open");
    open.flyout.element.remove();
    open.closed.fire();
  }

  #onPress(target: Element): void {
    if (!this.#open) return;
    const { flyout, anchor } = this.#open;
    if (!flyout.element.contains(target) && !anchor.contains(target)) this.close();
  }

  /** Escape closes it, and does nothing else then. */
  #onKey(event: KeyboardEvent): void {
    if (!this.#open || event.key !== "Escape" || isField(event.target)) return;
    event.stopPropagation();
    this.close();
  }
}

function isField(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && ["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName);
}

function place(element: HTMLElement, at: DOMRect): void {
  const { offsetWidth: width, offsetHeight: height } = element;
  // (from the edge of the button that is nearer to the edge of the page)
  const left = at.left < innerWidth / 2 ? at.left : at.right - width;
  element.style.left = `${Math.max(MARGIN, Math.min(innerWidth - width - MARGIN, left))}px`;
  const below = at.bottom + GAP;
  const above = at.top - GAP - height;
  const lowest = innerHeight - MARGIN - height;
  element.style.top = `${below <= lowest ? below : above >= MARGIN ? above : Math.max(MARGIN, lowest)}px`;
}
