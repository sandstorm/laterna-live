import type { SongFile } from "../../generated/index.ts";
import { EventEmitter } from "../event-emitter/event-emitter.ts";

/** Asks for the waveform of a sound file: a byte for each 1/50 s, how loud it is. `scene`: the timeline it belongs to (null: the
 *  music player). */
export type FetchPeaks = (scene: string | null, file: string) => Promise<Uint8Array>;

/** A waveform that did not come is asked for again after this long (ms). */
const RETRY_MS = 2000;

/** The waveforms of the sound files, each asked for once. */
export class Peaks {
  readonly #fetch: FetchPeaks;
  readonly #changed = new EventEmitter<void>();
  readonly #known = new Map<string, Uint8Array | null>();

  constructor(fetch: FetchPeaks) {
    this.#fetch = fetch;
  }

  /** After a waveform came in. */
  readonly onDidChange = this.#changed.event;

  /** The waveform of a `file` of the timeline `scene`, or of the music player (null: not here yet; it is asked for). */
  of(scene: string | null, { file, seconds }: Pick<SongFile, "file" | "seconds">): Uint8Array | null {
    if (seconds === null) return null;
    // (another length: another sound under the same name)
    const key = JSON.stringify([scene, file, seconds]);
    if (!this.#known.has(key)) void this.#load(key, scene, file);
    return this.#known.get(key) ?? null;
  }

  async #load(key: string, scene: string | null, file: string): Promise<void> {
    this.#known.set(key, null);
    try {
      this.#known.set(key, await this.#fetch(scene, file));
      this.#changed.fire();
    } catch {
      // (asked for again when it is drawn after a while)
      setTimeout(() => this.#known.delete(key), RETRY_MS);
    }
  }
}
