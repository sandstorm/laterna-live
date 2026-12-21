import { clamp01 } from "../../core/values/values.ts";
import { keep, kept } from "../device-storage/device-storage.ts";
import { html } from "../dom/dom.ts";
import "./live-screen.css";

/** The grid's rows, times their own height. */
const LOWEST = 0.45;
const HIGHEST = 2.5;
/** The lowest a fader gets (px, as in fader.css). */
const LOWEST_FADER = 64;
/** The line over the desk, the gap under its head, its padding (px). */
const DESK_FRAME = 24;
const KEPT = "cn-rows";

/**
 * The live screen: the grid with the buttons at its right, and the desk under it. The bar between them is dragged up or
 * down: the grid's rows (`--rows`, times their height) get lower or higher and the desk takes the rest. On a low screen
 * the rows are lower than wanted: the desk's head and a row of faders always fit.
 */
export class LiveScreen {
  readonly grid = html`<div class="live__grid"></div>`;
  readonly side = html`<div class="live__side"><span class="live__side-space" data-order="50"></span></div>`;
  readonly desk = html`<div class="live__desk"></div>`;
  readonly #divider = html`<div class="live__divider" title="drag: the grid higher or lower (double click: as it was)"><span class="live__divider-grip"></span></div>`;
  readonly element = html`<div class="live"><div class="live__deck">${this.grid}${this.side}</div>${this.#divider}${this.desk}</div>`;
  /** as chosen by hand (kept on this device) */
  #wanted = clampRows(Number(kept(KEPT)) || 1);
  #shown = 0;

  constructor() {
    this.#show(this.#wanted);
    this.#followDivider();
    if (typeof ResizeObserver !== "undefined") new ResizeObserver(() => this.fitRows()).observe(this.desk);
  }

  fitRows(): void {
    if (this.desk.clientHeight) this.#show(Math.min(this.#wanted, this.#highest()));
  }

  #show(rows: number): void {
    if (Math.abs(rows - this.#shown) < 0.002) return;
    this.#shown = rows;
    document.documentElement.style.setProperty("--rows", rows.toFixed(3));
  }

  #want(rows: number): void {
    this.#wanted = Math.min(clampRows(rows), this.#highest());
    this.#show(this.#wanted);
    keep(KEPT, this.#wanted.toFixed(3));
  }

  /** The height of the rows that stretch, at their own size (px): the grid marks their labels with `data-stretches`. */
  #stretchable(): number {
    const labels = [...this.grid.querySelectorAll<HTMLElement>("[data-stretches]")];
    return Math.max(1, labels.reduce((sum, label) => sum + label.offsetHeight, 0) / this.#shown);
  }

  /** As high as the rows may be so that the desk has room for its head (`data-desk-head`) and a row of faders. */
  #highest(): number {
    // (a page so low scrolls as a whole: room for all)
    if (matchMedia("(max-height: 560px)").matches) return HIGHEST;
    return clampRows(this.#shown + (this.desk.clientHeight - this.#deskNeeds()) / this.#stretchable());
  }

  #deskNeeds(): number {
    const item = ([...this.desk.children] as HTMLElement[]).find((child) => !child.hidden);
    const fader = item?.querySelector<HTMLElement>(".fader");
    const box = fader?.parentElement;
    if (!fader || !box) return 0;
    const head = item!.querySelector<HTMLElement>("[data-desk-head]")?.offsetHeight ?? 0;
    return head + box.offsetHeight - fader.offsetHeight + LOWEST_FADER + DESK_FRAME;
  }

  #followDivider(): void {
    const bar = this.#divider;
    let from: { y: number; rows: number; perRow: number } | null = null;
    bar.onpointerdown = (event) => {
      bar.setPointerCapture(event.pointerId);
      from = { y: event.clientY, rows: this.#shown, perRow: this.#stretchable() };
      bar.classList.add("live__divider--held");
    };
    bar.onpointermove = (event) => {
      if (from) this.#want(from.rows + (event.clientY - from.y) / from.perRow);
    };
    bar.onpointerup = bar.onpointercancel = () => {
      from = null;
      bar.classList.remove("live__divider--held");
    };
    bar.ondblclick = () => this.#want(1);
  }
}

function clampRows(rows: number): number {
  return LOWEST + clamp01((rows - LOWEST) / (HIGHEST - LOWEST)) * (HIGHEST - LOWEST);
}
