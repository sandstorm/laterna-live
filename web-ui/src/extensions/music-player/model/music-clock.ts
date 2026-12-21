import type { MusicPart } from "../../../generated/index.ts";

/** Whether music is heard, or about to be. */
export function isRunning({ state }: MusicPart): boolean {
  return state !== "stopped";
}

/** Where the song is now: the show says it only when something changes, and it goes on from there. */
export class MusicClock {
  #last: MusicPart | null = null;
  #at = 0;

  /** `music`: as the show sent it, at `now` (ms). */
  tell(music: MusicPart, now: number): void {
    if (music === this.#last) return;
    this.#last = music;
    this.#at = now;
  }

  /** Seconds in the current song. */
  position(now: number): number {
    if (!this.#last) return 0;
    const { state, position } = this.#last;
    const goesOn = state === "playing" || state === "fadingOut";
    const at = position + (goesOn ? (now - this.#at) / 1000 : 0);
    return Math.min(Math.max(0, at), currentSong(this.#last)?.seconds ?? Infinity);
  }
}

/** The song that plays, or that it stands at. */
export function currentSong({ songs, current }: MusicPart) {
  return songs.find(({ id }) => id === current);
}
