import type { Command } from "../../../generated/index.ts";

/** How often the show hears where a playhead moved by hand is (ms): its monitor outputs follow it like tape. */
export const SCRUB_EVERY_MS = 20;

export interface ScrubPorts {
  send(command: Command): void;
  /** The page's clock (ms). */
  now(): number;
  later(run: () => void, ms: number): void;
}

interface Mark {
  readonly scene: string;
  readonly at: number;
  /** when the playhead was there (ms) */
  readonly moment: number;
}

/**
 * Says where the playhead of a standing timeline is while it is moved by hand (dragged, by the wheel, by the arrow keys), at most
 * every `SCRUB_EVERY_MS`: the latest place, with the moment it was there, so that the show hears its pace even when a mark comes
 * late. Nothing is sent while it does not move.
 */
export class ScrubSender {
  readonly #ports: ScrubPorts;
  #sent = -Infinity;
  /** the latest place, waiting for its turn */
  #waiting: Mark | null = null;

  constructor(ports: ScrubPorts) {
    this.#ports = ports;
  }

  moved(scene: string, at: number): void {
    const mark = { scene, at, moment: this.#ports.now() };
    if (this.#waiting) {
      this.#waiting = mark;
      return;
    }
    const wait = this.#sent + SCRUB_EVERY_MS - mark.moment;
    if (wait <= 0) return this.#send(mark);
    this.#waiting = mark;
    this.#ports.later(() => this.#sendWaiting(), wait);
  }

  #sendWaiting(): void {
    const mark = this.#waiting;
    this.#waiting = null;
    if (mark) this.#send(mark);
  }

  #send({ scene, at, moment }: Mark): void {
    this.#sent = this.#ports.now();
    this.#ports.send({ timeline: scene, do: "scrub", at, moment: moment / 1000 });
  }
}
