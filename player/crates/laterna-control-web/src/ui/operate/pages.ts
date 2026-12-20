// The banks side by side in one scroller that snaps to a bank (grid.css: scroll snap). A finger, or two on a
// trackpad, scroll it; the browser moves and snaps it, and where it comes to rest is the shown bank. A bank shown
// otherwise (its button, PageDown, the APC, another page) scrolls there. While it scrolls, the bank row's yellow goes
// along. Pages out of sight are not drawn (content-visibility).
import { currentState } from "./link.ts";
import { bankOf, showBank } from "./banks.ts";

/** no scroll events for this long (ms): it has come to rest (sooner where the browser says "scrollend") */
const REST_MS = 150;

/** the scroller of the grid built last */
let pages: HTMLElement | null = null;
/** the last scroll event (ms; performance.now) */
let scrolled = -Infinity;
let rest = 0;

/** It moves: scroll events keep coming (a finger, the motion after it, or a slide to a bank shown otherwise). */
function moving(): boolean {
  return performance.now() - scrolled < REST_MS;
}

function activeMe() {
  const state = currentState();
  return state.mes[state.activeMe];
}

/** From one bank to the next (px): a page and the gap. */
function stride(el: HTMLElement): number {
  const [first, second] = el.children as unknown as HTMLElement[];
  return Math.max(1, second.offsetLeft - first.offsetLeft);
}

/** The bank the scroller shows, as a fraction while it moves. */
function position(el: HTMLElement): number {
  return el.scrollLeft / stride(el);
}

/** The bank row: the yellow on the bank at `at` (between two while it moves). */
function highlight(at: number, shown: number): void {
  document.querySelectorAll<HTMLElement>("#grid .head .bankb").forEach((button, k) => {
    button.classList.toggle("on", k === shown);
    button.classList.toggle("near", at !== shown);
    button.style.setProperty("--near", String(Math.max(0, 1 - Math.abs(k - at))));
  });
}

/** The grid was built (grid.ts): its scroller at bank `shown`. */
export function builtPages(el: HTMLElement, shown: number): void {
  pages = el;
  scrolled = -Infinity;
  el.scrollLeft = shown * stride(el);
  el.addEventListener("scroll", () => {
    scrolled = performance.now();
    highlight(position(el), bankOf(activeMe()));
    clearTimeout(rest);
    rest = setTimeout(settled, REST_MS);
  });
  el.addEventListener("scrollend", () => {
    scrolled = -Infinity;
    settled();
  });
}

/** It has come to rest: the bank there is shown. */
function settled(): void {
  clearTimeout(rest);
  if (!pages) return;
  const at = Math.round(position(pages));
  if (at !== bankOf(activeMe())) showBank(at);
  else highlight(at, at);
}

/** Each state (main.ts): a bank shown otherwise scrolls there; not while the scroller moves. */
export function syncPages(): void {
  if (!pages || moving()) return;
  const shown = bankOf(activeMe());
  if (Math.round(position(pages)) !== shown) {
    pages.scrollTo({ left: shown * stride(pages), behavior: "smooth" });
  }
  highlight(shown, shown);
}

// another width: the same bank in view
addEventListener("resize", () => pages && !moving() && (pages.scrollLeft = bankOf(activeMe()) * stride(pages)));
