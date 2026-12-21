import type { BeatPage } from "../../../generated/index.ts";

/** A dot is lit for this share of its beat. */
const LIT = 0.6;

/** The beat between two states: it goes on from the last one told, at its tempo. */
export class BeatClock {
  #told: { beat: number; bpm: number; at: number } | null = null;

  /** What the show says at `now` (ms). */
  tell({ beat, bpm }: Pick<BeatPage, "beat" | "bpm">, now: number): void {
    this.#told = beat == null || bpm == null ? null : { beat, bpm, at: now };
  }

  /** The beat of the bar (0..3) that is lit at `now` (ms); null: none, between two beats or without a tempo. */
  litBeat(now: number): number | null {
    if (!this.#told) return null;
    const { beat, bpm, at } = this.#told;
    const current = beat + ((now - at) / 60_000) * bpm;
    if (current - Math.floor(current) >= LIT) return null;
    return Math.floor(((current % 4) + 4) % 4);
  }
}
