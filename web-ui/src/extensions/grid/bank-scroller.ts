import { showBank } from "../../core/banks/banks.ts";
import type { Show } from "../../core/show/show.ts";

/** No scroll events for this long (ms): it has come to rest (sooner where the browser says "scrollend"). */
const REST_MS = 150;

/**
 * The banks side by side in one scroller that snaps to a bank; the browser moves and snaps it.
 *
 * Which bank is shown is the ME's `bank`, and the scroller follows it. Only the operator's hand changes it: a swipe that has
 * come to rest, and a press on a button of another bank. A scroller moves for other reasons too (it slides to a bank shown by
 * its button, a key, the APC or another page; the browser snaps it again when the layout changes): that never chooses a bank,
 * or two open pages would push each other around.
 */
export class BankScroller {
  readonly #element: HTMLElement;
  readonly #head: HTMLElement;
  readonly #show: Show;
  /** the ME whose banks it was last put at, and how far apart they were ("": to be put at the shown bank) */
  #placed = "";
  /** the last scroll event (ms) */
  #scrolled = -Infinity;
  #rest: ReturnType<typeof setTimeout> | undefined;
  /** a finger is on it */
  #touched = false;
  /** the operator swiped it, and it has not come to rest */
  #swiped = false;

  /** `element` has a child per bank, `head` a button per bank. */
  constructor(element: HTMLElement, head: HTMLElement, show: Show) {
    this.#element = element;
    this.#head = head;
    this.#show = show;
    for (const type of ["touchstart", "touchmove", "touchend", "touchcancel"] as const) element.addEventListener(type, (event) => this.#onTouch(event), { passive: true });
    element.addEventListener("wheel", (event) => this.#onWheel(event), { passive: true });
    element.addEventListener("scroll", () => this.#onScroll());
    element.addEventListener("scrollend", () => {
      this.#scrolled = -Infinity;
      this.#settled();
    });
    // (before the button's own handler: what is pressed is in the bank that is shown, whatever moved the scroller there)
    element.addEventListener("click", (event) => this.#onPress(event.target as Element), { capture: true });
    addEventListener("resize", () => this.follow());
  }

  /** Goes to the shown bank; not while the operator swipes, or it still moves. With another ME's banks, or another width, it
   *  is there at once. */
  follow(): void {
    const element = this.#element;
    if (element.clientWidth === 0) {
      this.#placed = "";
      return;
    }
    const { name, bank } = this.#show.activeMe;
    const place = `${name} ${this.#stride()}`;
    if (place !== this.#placed) {
      this.#placed = place;
      this.#swiped = false;
      element.scrollLeft = bank * this.#stride();
    }
    this.#light(this.#swiped ? this.#bankInView() : bank);
    const slides = performance.now() - this.#scrolled < REST_MS;
    if (!this.#touched && !this.#swiped && !slides && this.#bankInView() !== bank) element.scrollTo({ left: bank * this.#stride(), behavior: "smooth" });
  }

  /** From one bank to the next (px). */
  #stride(): number {
    const [first, second] = this.#element.children as unknown as HTMLElement[];
    return first && second ? Math.max(1, second.offsetLeft - first.offsetLeft) : 1;
  }

  /** The bank in the middle of the scroller. (One can be wider than the scroller: 16 columns on a small screen.) */
  #bankInView(): number {
    const at = Math.floor((this.#element.scrollLeft + this.#element.clientWidth / 2) / this.#stride());
    return Math.min(this.#element.children.length - 1, Math.max(0, at));
  }

  #light(bank: number): void {
    this.#head.querySelectorAll(".bank-button").forEach((button, k) => button.classList.toggle("bank-button--shown", k === bank));
  }

  #onTouch(event: TouchEvent): void {
    this.#touched = event.touches.length > 0;
    if (event.type === "touchmove") this.#swiped = true;
    this.#restSoon();
  }

  #onWheel(event: WheelEvent): void {
    if (event.deltaX === 0 && !event.shiftKey) return;
    this.#swiped = true;
    this.#restSoon();
  }

  #onScroll(): void {
    this.#scrolled = performance.now();
    if (this.#swiped) this.#light(this.#bankInView());
    this.#restSoon();
  }

  #onPress(target: Element): void {
    const page = target.closest(".grid__page");
    if (!page || !target.closest("button")) return;
    this.#swiped = false;
    const bank = [...this.#element.children].indexOf(page);
    if (bank !== this.#show.activeMe.bank) showBank(this.#show, bank);
  }

  #restSoon(): void {
    clearTimeout(this.#rest);
    this.#rest = setTimeout(() => this.#settled(), REST_MS);
  }

  /** It has come to rest: after a swipe the bank there is shown; moved by anything else, it goes to the shown one. */
  #settled(): void {
    clearTimeout(this.#rest);
    if (this.#touched) return;
    // (no width: another screen is shown)
    const swiped = this.#swiped && this.#element.clientWidth > 0;
    this.#swiped = false;
    const bank = this.#bankInView();
    if (swiped && bank !== this.#show.activeMe.bank) showBank(this.#show, bank);
    else this.follow();
  }
}
