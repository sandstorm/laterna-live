// The banks side by side in one scroller that snaps to a bank (grid.css: scroll snap). A finger, or two on a
// trackpad, scroll it; the browser moves and snaps it.
//
// Which bank is shown is said by one value, `bankOf`; the scroller follows it (`syncPages`). Only the operator's hand
// changes it: a swipe, once it has come to rest, and a press on a button of a bank, which shows that bank. A scroller
// moves for other reasons too (it slides to a bank shown by its button, PageDown, the APC or another page; the browser
// snaps it again when the layout changes): that never chooses a bank, or two open pages would push each other around.
import { currentState, redraw } from "./link.ts";
import { bankOf, showBank } from "./banks.ts";

/** no scroll events for this long (ms): it has come to rest (sooner where the browser says "scrollend") */
const REST_MS = 150;

/** the scroller */
let pages: HTMLElement | null = null;
/** the ME whose banks it was last put at, and how far apart they were ("": to be put at the shown bank) */
let placed = "";
/** the last scroll event (ms; performance.now) */
let scrolled = -Infinity;
let rest: ReturnType<typeof setTimeout> | undefined;
/** a finger is on it */
let touched = false;
/** the operator swiped it, and it has not come to rest */
let swiped = false;

function activeMe() {
  const state = currentState();
  return state.mes[state.activeMe];
}

/** From one bank to the next (px): a page and the gap. */
function stride(el: HTMLElement): number {
  const [first, second] = el.children as unknown as HTMLElement[];
  return Math.max(1, second.offsetLeft - first.offsetLeft);
}

/** The bank in the middle of the scroller. (A page can be wider than the scroller: 16 columns on a small screen.) */
function bankInView(el: HTMLElement): number {
  const at = Math.floor((el.scrollLeft + el.clientWidth / 2) / stride(el));
  return Math.min(el.children.length - 1, Math.max(0, at));
}

/** The bank row: the yellow on bank `bank`. */
function highlight(bank: number): void {
  document.querySelectorAll<HTMLElement>("#grid .head .bankb").forEach((button, k) => button.classList.toggle("on", k === bank));
}

/** Looks again in a moment whether it has come to rest. */
function restSoon(): void {
  clearTimeout(rest);
  rest = setTimeout(settled, REST_MS);
}

/** `el` is the grid's scroller (grid.ts, after every build: it is the same one, a build keeps it). */
export function followPages(el: HTMLElement): void {
  if (el === pages) return;
  pages = el;
  placed = "";

  const touch = (ev: TouchEvent) => {
    touched = ev.touches.length > 0;
    if (ev.type === "touchmove") swiped = true;
    restSoon();
  };
  for (const type of ["touchstart", "touchmove", "touchend", "touchcancel"] as const) el.addEventListener(type, touch, { passive: true });
  const wheel = (ev: WheelEvent) => {
    if (ev.deltaX === 0 && !ev.shiftKey) return;
    swiped = true;
    restSoon();
  };
  el.addEventListener("wheel", wheel, { passive: true });
  el.addEventListener("scroll", () => {
    scrolled = performance.now();
    if (swiped) highlight(bankInView(el));
    restSoon();
  });
  el.addEventListener("scrollend", () => {
    scrolled = -Infinity;
    settled();
  });
  // before the button's own handler: what is pressed is in the bank that is shown, whatever moved the scroller there
  el.addEventListener("click", (ev) => pressedIn(el, ev.target as Element), { capture: true });
}

/** A button was pressed: its bank is the shown one. */
function pressedIn(el: HTMLElement, target: Element): void {
  const page = target.closest(".page");
  if (el !== pages || !page || !target.closest("button")) return;
  swiped = false;
  const bank = [...el.children].indexOf(page);
  if (bank !== bankOf(activeMe())) showBank(bank);
}

/** It has come to rest: after a swipe the bank there is shown; moved by anything else, it goes to the shown one. */
function settled(): void {
  clearTimeout(rest);
  if (!pages || touched) return;
  const bySwipe = swiped && pages.clientWidth > 0; // (0: arrange is shown instead)
  swiped = false;
  if (bySwipe) {
    const bank = bankInView(pages);
    if (bank !== bankOf(activeMe())) return showBank(bank);
  }
  redraw();
}

/** Each state (main.ts): the scroller goes to the shown bank; not while the operator swipes or it still moves. With
 *  another ME's banks, another width of them, or after arrange it is there at once (and a swipe ends). */
export function syncPages(): void {
  if (!pages) return;
  if (pages.clientWidth === 0) {
    placed = "";
    return;
  }
  const me = activeMe();
  const shown = bankOf(me);
  const place = `${me.name} ${stride(pages)}`;
  if (place !== placed) {
    placed = place;
    swiped = false;
    pages.scrollLeft = shown * stride(pages);
  }
  highlight(swiped ? bankInView(pages) : shown);
  const slides = performance.now() - scrolled < REST_MS;
  if (!touched && !swiped && !slides && bankInView(pages) !== shown) pages.scrollTo({ left: shown * stride(pages), behavior: "smooth" });
}

// another width: the same bank in view
addEventListener("resize", redraw);
