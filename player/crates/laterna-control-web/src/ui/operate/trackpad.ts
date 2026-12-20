// A sideways swipe on a trackpad (two fingers) shows the next or the previous bank, anywhere on Operate but where
// something scrolls sideways itself. A page gets no three-finger swipes: the system keeps those.
import { currentState } from "./link.ts";
import { bankOf, showBank } from "./banks.ts";
import { arranging } from "./view.ts";

/** this far sideways (px), and mostly sideways, is a swipe */
const SWIPE = 60;
/** no wheel events for this long (ms): the swipe, with the motion after it, is over */
const QUIET = 250;

let swipe: { dx: number; dy: number; done: boolean } | null = null;
let quietTimer = 0;

function scrollsSideways(target: EventTarget | null): boolean {
  for (let el = target instanceof Element ? target : null; el; el = el.parentElement) {
    const overflow = getComputedStyle(el).overflowX;
    if ((overflow === "auto" || overflow === "scroll") && el.scrollWidth > el.clientWidth + 2) return true;
  }
  return false;
}

document.addEventListener(
  "wheel",
  (ev) => {
    if (arranging || ev.ctrlKey) return; // ctrl: a pinch
    if (!swipe) {
      if (Math.abs(ev.deltaX) <= Math.abs(ev.deltaY) || scrollsSideways(ev.target)) return;
      swipe = { dx: 0, dy: 0, done: false };
    }
    ev.preventDefault(); // no "back" in the browser
    clearTimeout(quietTimer);
    quietTimer = setTimeout(() => (swipe = null), QUIET);
    swipe.dx += ev.deltaX;
    swipe.dy += ev.deltaY;
    if (swipe.done || Math.abs(swipe.dx) < SWIPE || Math.abs(swipe.dx) < 2 * Math.abs(swipe.dy)) return;
    swipe.done = true; // one bank per swipe
    const state = currentState();
    showBank(bankOf(state.mes[state.activeMe]) + (swipe.dx > 0 ? 1 : -1));
  },
  { passive: false },
);
