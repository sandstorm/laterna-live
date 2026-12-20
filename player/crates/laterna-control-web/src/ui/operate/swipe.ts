// Banks by swiping: the bank's columns follow a finger, the mouse or two fingers on a trackpad, and slide over to the
// next or the previous bank, or back. Dots under the grid show the banks that have scenes, the shown one long.
// A page gets no three-finger swipes: the system keeps those. Where the columns do not fit they scroll instead.
import { html } from "../common.ts";
import { currentState } from "./link.ts";
import { banksOf, bankOf, showBank } from "./banks.ts";
import { arranging } from "./view.ts";

/** dragged this part of the width: the next bank */
const FAR = 0.2;
/** a trackpad swipe this far (px) is enough too */
const FAR_TRACKPAD = 120;
/** let go this fast (px/ms): the next bank, however short */
const FLICK = 0.45;
/** this far (px), and more sideways than up or down, a press is a drag */
const DRAG = 10;
/** where there is no bank, the columns move only this part of the way */
const RUBBER = 0.25;
/** the slide, as in grid.css */
const SLIDE_MS = 200;

function activeMe() {
  const state = currentState();
  return state.mes[state.activeMe];
}

/** The banks with scenes. */
function filledBanks(): number[] {
  return banksOf(activeMe()).flatMap((bank, n) => (bank.some((i) => i !== null) ? [n] : []));
}

/** The bank with scenes next to the shown one: `step` 1 the next, -1 the previous. */
function neighbour(step: number): number | null {
  const shown = bankOf(activeMe());
  const filled = filledBanks();
  return (step > 0 ? filled.find((n) => n > shown) : filled.reverse().find((n) => n < shown)) ?? null;
}

function grid(): HTMLElement | null {
  return document.querySelector<HTMLElement>("#grid .grid");
}

function wrap(): HTMLElement | null {
  return document.querySelector<HTMLElement>("#grid .gridwrap");
}

function allFit(): boolean {
  const w = wrap();
  return !!w && w.scrollWidth <= w.clientWidth + 2;
}

/** The columns `dx` px aside, as the finger has them (`moving`: no transition). */
function place(g: HTMLElement, dx: number, moving: boolean): void {
  g.classList.toggle("moving", moving);
  g.style.setProperty("--swipe", `${dx}px`);
  dots(dx / g.clientWidth);
}

/** Follows a drag of `dx` px. */
function follow(dx: number): void {
  const g = grid();
  if (!g) return;
  place(g, neighbour(dx < 0 ? 1 : -1) === null ? dx * RUBBER : dx, true);
}

/** the columns that are leaving and where they go, when the grid is built for the next bank */
let leaving: { from: number; step: number; columns: HTMLElement } | null = null;

/** Ends a drag of `dx` px let go at `speed` px/ms: the next or previous bank, or back. */
function release(dx: number, speed: number, far = false): void {
  const g = grid();
  if (!g) return;
  const step = dx < 0 ? 1 : -1;
  const to = far || Math.abs(dx) > g.clientWidth * FAR || Math.abs(speed) > FLICK ? neighbour(step) : null;
  if (to === null) return place(g, 0, false);
  slideTo(to, step, dx);
}

/** Shows bank `to`, its columns coming in from the side of `step` (1: from the right), the old ones leaving from `from` px. */
function slideTo(to: number, step: number, from = 0): void {
  const g = grid();
  if (g) {
    const columns = g.cloneNode(true) as HTMLElement;
    columns.classList.add("leaving");
    leaving = { from, step, columns };
  }
  showBank(to);
}

/** The grid was built (grid.ts): the old bank's columns slide out, the new ones in. */
export function builtGrid(): void {
  dots(0);
  wrap()?.classList.toggle("fits", allFit());
  const g = grid();
  const w = wrap();
  if (!leaving || !g || !w) return;
  const { from, step, columns } = leaving;
  leaving = null;
  const width = g.clientWidth;
  w.append(columns);
  place(columns, from, true);
  place(g, from + step * width, true);
  void g.offsetWidth; // from there
  place(columns, from - step * width, false);
  place(g, 0, false);
  setTimeout(() => columns.remove(), SLIDE_MS);
}

/** The dots under the grid; `progress`: the drag, in widths. */
function dots(progress: number): void {
  const box = document.getElementById("bankdots");
  if (!box) return;
  const filled = filledBanks();
  const shown = filled.indexOf(bankOf(activeMe()));
  if (box.childElementCount !== filled.length) {
    box.replaceChildren(...filled.map((n) => html`<button title=${`bank ${n + 1}`} onclick=${() => slideTo(n, n > bankOf(activeMe()) ? 1 : -1)}></button>`));
  }
  box.hidden = filled.length < 2;
  const at = shown - progress;
  [...box.children].forEach((dot, k) => (dot as HTMLElement).style.setProperty("--near", String(Math.max(0, 1 - Math.abs(k - at)))));
}

addEventListener("resize", () => wrap()?.classList.toggle("fits", allFit()));

// --- a finger or the mouse on the grid

let press: { id: number; x: number; y: number; t: number; dragging: boolean; lastX: number; lastT: number; speed: number } | null = null;

document.addEventListener("pointerdown", (ev) => {
  if (arranging || !ev.isPrimary || ev.button !== 0 || !(ev.target as Element).closest?.("#grid .gridwrap") || !allFit()) return;
  press = { id: ev.pointerId, x: ev.clientX, y: ev.clientY, t: ev.timeStamp, dragging: false, lastX: ev.clientX, lastT: ev.timeStamp, speed: 0 };
});

document.addEventListener("pointermove", (ev) => {
  if (!press || ev.pointerId !== press.id) return;
  const dx = ev.clientX - press.x;
  if (!press.dragging) {
    if (Math.abs(dx) < DRAG || Math.abs(dx) < Math.abs(ev.clientY - press.y)) return;
    press.dragging = true;
    (ev.target as Element).setPointerCapture?.(ev.pointerId);
  }
  const dt = ev.timeStamp - press.lastT;
  if (dt > 0) press.speed = 0.7 * ((ev.clientX - press.lastX) / dt) + 0.3 * press.speed;
  press.lastX = ev.clientX;
  press.lastT = ev.timeStamp;
  follow(dx);
});

function lift(ev: PointerEvent): void {
  if (!press || ev.pointerId !== press.id) return;
  const { dragging, x, speed, lastT } = press;
  press = null;
  if (!dragging) return;
  clicksOffUntil = ev.timeStamp + 300; // the press was a drag, not a press of the button it began on
  release(ev.clientX - x, ev.timeStamp - lastT > 80 ? 0 : speed);
}
/** a drag just ended: no click */
let clicksOffUntil = 0;
addEventListener("click", (ev) => ev.timeStamp < clicksOffUntil && (ev.stopPropagation(), ev.preventDefault()), { capture: true });
document.addEventListener("pointerup", lift);
document.addEventListener("pointercancel", lift);

// --- two fingers on a trackpad (wheel events), anywhere on Operate

/** the trackpad's swipe: its distance; `over`: decided, what comes after it is the motion running out */
let wheel: { dx: number; over: boolean; last: number } | null = null;
let quiet = 0;

document.addEventListener(
  "wheel",
  (ev) => {
    if (arranging || ev.ctrlKey || !grid()) return; // ctrl: a pinch
    const d = Math.abs(ev.deltaX);
    // a new swipe while the last one's motion still runs out: it speeds up where that only slows down
    if (wheel?.over && d > 2 * wheel.last + 4) wheel = null;
    if (!wheel) {
      if (d <= Math.abs(ev.deltaY) || !allFit()) return;
      wheel = { dx: 0, over: false, last: d };
    }
    ev.preventDefault(); // no "back" in the browser
    clearTimeout(quiet);
    quiet = setTimeout(() => {
      if (wheel && !wheel.over) release(-wheel.dx, 0);
      wheel = null;
    }, 90);
    wheel.last = d;
    if (wheel.over) return;
    wheel.dx += ev.deltaX;
    const g = grid()!;
    if (Math.abs(wheel.dx) < Math.min(FAR_TRACKPAD, g.clientWidth * FAR)) return follow(-wheel.dx);
    wheel.over = true;
    release(-wheel.dx, 0, true);
  },
  { passive: false },
);
