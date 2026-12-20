// Banks by swiping: the bank's columns follow a finger, the mouse or two fingers on a trackpad, and slide over to the
// next or the previous bank, or back: when let go (a trackpad: when its motion has run out) far enough or fast.
// A page gets no three-finger swipes: the system keeps those. Where the columns do not fit they scroll instead.
import { html } from "../common.ts";
import { currentState } from "./link.ts";
import { banksOf, bankOf, showBank } from "./banks.ts";
import { arranging } from "./view.ts";
import { bankCells } from "./grid.ts";

/** dragged this part of the width: the next bank */
const FAR = 0.3;
/** a trackpad swipe still going this far (part of the width): the next bank, before the motion has run out */
const NEARLY = 0.8;
/** let go this fast (px/ms): the next bank, however short */
const FLICK = 0.6;
/** this far (px), and more sideways than up or down, a press is a drag */
const DRAG = 6;
/** where there is no bank, the columns move only this part of the way */
const RUBBER = 0.25;
/** the slide, as in grid.css */
const SLIDE_MS = 320;
/** the gap between columns, as in grid.css */
const GAP = 6;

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
  const g = grid();
  return !!w && !!g && g.offsetWidth <= w.clientWidth + 2;
}

/** The grid's columns are a bank this far apart (px): its width and the gap between columns. */
function span(g: HTMLElement): number {
  return g.clientWidth + GAP;
}

/** the banks beside the shown one, out of sight until a drag: the previous and the next */
let sides: { prev: Side | null; next: Side | null } | null = null;
type Side = { n: number; pane: HTMLElement };
/** the end of a slide to another bank */
let ending = 0;
/** a slide to another bank that has not ended: a new drag ends it at once */
let arriving: (() => void) | null = null;

/** Bank `n`'s columns in a copy of the grid's frame, beside the shown bank. */
function side(g: HTMLElement, n: number | null): Side | null {
  if (n === null) return null;
  const pane = g.cloneNode(false) as HTMLElement;
  pane.className = "grid beside moving";
  // the bank row and its rule stay: in the pane, empty copies hold their places (the rule spans the row)
  pane.append(...[...g.querySelectorAll(":scope > :not(.slides)")].map((cell) => cell.cloneNode(false)));
  pane.append(...bankCells(activeMe(), banksOf(activeMe())[n]));
  wrap()!.append(pane);
  return { n, pane };
}

/** The banks beside the shown one, drawn out of sight as soon as the grid is (a drag finds them ready, their pictures
 *  loaded); none where the columns do not fit (they scroll instead). */
function prepare(): void {
  const g = grid();
  const fits = allFit();
  wrap()?.classList.toggle("fits", fits);
  if (!fits) return end();
  if (!sides && g) sides = { prev: side(g, neighbour(-1)), next: side(g, neighbour(1)) };
  place(0, true);
}

/** A drag starts: a slide still running ends at once. */
function begin(): void {
  clearTimeout(ending);
  arriving?.();
  if (!sides) prepare();
}

function end(): void {
  sides?.prev?.pane.remove();
  sides?.next?.pane.remove();
  sides = null;
}

/** The shown bank `dx` px aside and its neighbours beside it (`moving`: as the finger has them, no transition). */
function place(dx: number, moving: boolean): void {
  const g = grid();
  if (!g) return;
  const set = (el: HTMLElement | undefined, x: number) => {
    el?.classList.toggle("moving", moving);
    el?.style.setProperty("--swipe", `${x}px`);
  };
  set(g, dx);
  set(sides?.prev?.pane, dx - span(g));
  set(sides?.next?.pane, dx + span(g));
  highlight(dx / span(g));
}

/** Follows a drag of `dx` px. */
function follow(dx: number): void {
  begin();
  const toward = dx < 0 ? sides?.next : sides?.prev;
  place(toward ? dx : dx * RUBBER, true);
}

/** Ends a drag of `dx` px let go at `speed` px/ms: the next or previous bank, or back. */
function release(dx: number, speed: number, far = false): void {
  const g = grid();
  if (!g) return;
  const step = dx < 0 ? 1 : -1;
  const to = far || Math.abs(dx) > g.clientWidth * FAR || Math.abs(speed) > FLICK ? neighbour(step) : null;
  if (to !== null) return slideTo(to, step);
  place(0, false);
}

/** Slides bank `to` in from the side of `step` (1: from the right), then shows it. */
function slideTo(to: number, step: number): void {
  begin();
  const g = grid();
  if (!g || !sides) return;
  const key = step > 0 ? "next" : "prev";
  if (sides[key]?.n !== to) {
    sides[key]?.pane.remove();
    sides[key] = side(g, to);
    place(Number(g.style.getPropertyValue("--swipe").replace("px", "")) || 0, true);
    void g.offsetWidth; // from there
  }
  place(-step * span(g), false);
  arriving = () => {
    arriving = null;
    clearTimeout(ending);
    landing = to;
    showBank(to); // builds the grid with the columns that slid in (arrivedCells)
    landing = null;
    end();
  };
  ending = setTimeout(arriving, SLIDE_MS + 30); // once the transition has ended
}

/** the bank whose columns just slid in, while the grid is built for it */
let landing: number | null = null;

/** The columns of bank `n` that just slid in: the grid takes them as they are (built again, their pictures would flash). */
export function arrivedCells(n: number): HTMLElement[] | null {
  const pane = landing === n ? [sides?.prev, sides?.next].find((s) => s?.n === n)?.pane : null;
  return pane ? [...pane.querySelectorAll<HTMLElement>(":scope > .slides")] : null;
}

/** The grid was built (grid.ts). */
export function builtGrid(): void {
  end();
  prepare();
}

/** The bank row while a drag lasts: the yellow goes over from the shown bank to the one coming in; `progress`: the drag, in widths. */
function highlight(progress: number): void {
  const filled = filledBanks();
  const at = filled.indexOf(bankOf(activeMe())) - progress;
  document.querySelectorAll<HTMLElement>("#grid .gridwrap > .grid:not(.beside) .bankb").forEach((button, n) => {
    const k = filled.indexOf(n);
    button.classList.toggle("near", progress !== 0);
    button.style.setProperty("--near", String(k < 0 ? 0 : Math.max(0, 1 - Math.abs(k - at))));
  });
}

addEventListener("resize", () => !press && !wheel && !arriving && prepare());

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

/** the trackpad's swipe: its distance; `over`: decided (it went nearly a whole bank), what comes after it is the motion running out */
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
    // the columns go along, the motion after the fingers too; where that ends decides
    if (Math.abs(wheel.dx) < span(g) * NEARLY) return follow(-wheel.dx);
    wheel.over = true;
    release(-wheel.dx, 0, true);
  },
  { passive: false },
);
