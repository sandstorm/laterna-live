/**
 * A drag or a held key that adjusts the routing: it ends when it is let go. The page may never hear that (the window goes
 * to the background, the system takes the touch), and the routing page follows the show again only after the end; so
 * leaving the page ends it too.
 */
export class Gesture {
  readonly #end: () => void;
  #isOn = false;

  /** `end`: once per gesture, however it ends. */
  constructor(end: () => void) {
    this.#end = end;
  }

  get isOn(): boolean {
    return this.#isOn;
  }

  /** It adjusts something: from now on it ends with the page left as well. */
  began(): void {
    if (this.#isOn) return;
    this.#isOn = true;
    window.addEventListener("blur", this.ended);
    document.addEventListener("visibilitychange", this.ended);
  }

  /** Let go, or the page left; nothing when it did not begin. */
  readonly ended = (): void => {
    if (!this.#isOn) return;
    this.#isOn = false;
    window.removeEventListener("blur", this.ended);
    document.removeEventListener("visibilitychange", this.ended);
    this.#end();
  };
}
