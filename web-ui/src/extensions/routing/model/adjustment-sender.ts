/** The least time between two sends (ms). */
const EVERY_MS = 150;

/** Sends a brightness or a section while it is dragged: at once, but not more often than the show can take. */
export class AdjustmentSender {
  readonly #send: () => void;
  #sentAt = -Infinity;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(send: () => void) {
    this.#send = send;
  }

  soon(): void {
    clearTimeout(this.#timer);
    const wait = EVERY_MS - (Date.now() - this.#sentAt);
    if (wait <= 0) this.now();
    else this.#timer = setTimeout(() => this.now(), wait);
  }

  now(): void {
    clearTimeout(this.#timer);
    this.#sentAt = Date.now();
    this.#send();
  }
}
