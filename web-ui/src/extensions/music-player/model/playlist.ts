import type { MusicSong, MusicSongId } from "../../../generated/index.ts";

/** Minutes and seconds. */
export function clockText(seconds: number): string {
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

/** What a song is made louder or quieter by, in whole dB. */
export function gainText(gain: number): string {
  const whole = Math.round(gain);
  return `${whole > 0 ? "+" : whole < 0 ? "−" : "±"}${Math.abs(whole)} dB`;
}

/** The playlist with `song` at the place `to` (0..). */
export function movedTo(songs: readonly MusicSong[], song: MusicSongId, to: number): MusicSong[] {
  const others = songs.filter(({ id }) => id !== song);
  const moved = songs.filter(({ id }) => id === song);
  return [...others.slice(0, to), ...moved, ...others.slice(to)];
}

/** The song after `song` (null: it is the last). */
export function songAfter(songs: readonly MusicSong[], song: MusicSongId): MusicSongId | null {
  return songs[songs.findIndex(({ id }) => id === song) + 1]?.id ?? null;
}
