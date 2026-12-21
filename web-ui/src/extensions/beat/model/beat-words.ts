import type { BeatPage } from "../../../generated/index.ts";

/** A choice of a menu: its value and what it says. */
export type Option = readonly [value: string, label: string];

/** The input that is no device: what the music player plays (as laterna-core calls it). */
export const MUSIC_PLAYER = "@music";

/** What the tempo follows, in words. */
export function tempoInWords(beat: BeatPage): string {
  if (beat.fromSong) return "from the song";
  if (!beat.auto) return "set by hand (TAP or typed): “auto” follows the sound again";
  if (!beat.input) return "choose a sound input below, or TAP";
  if (hearsNothing(beat)) return "no sound to follow";
  if (beat.input === MUSIC_PLAYER) return "from the music player's songs";
  if (beat.bpm == null) return "listening: the first tempo takes about 4 seconds of music";
  if (beat.confidence < 0.15) return "keeps the tempo: no clear beat right now";
  return `follows the sound (${Math.round(beat.confidence * 100)} % sure)`;
}

/** An input is chosen, and nothing comes from it. */
export function hearsNothing(beat: BeatPage): boolean {
  return !!beat.input && (!!beat.error || beat.silent);
}

/** Why the input is not heard; empty while it is. */
export function soundProblem(beat: BeatPage): string {
  if (beat.error) return beat.error;
  if (!beat.silent) return "";
  return `“${beat.input}” is silent: is something playing into it? macOS must also allow the terminal the microphone (System Settings › Privacy & Security › Microphone).`;
}

/** The sound inputs to choose from; the one set stays a choice when it is not there. */
export function inputOptions(beat: BeatPage): Option[] {
  const options: Option[] = [["", "none"], [MUSIC_PLAYER, "Music player"], ...beat.devices.map((device): Option => [device.name, device.name])];
  const isThere = beat.input === MUSIC_PLAYER || beat.devices.some((device) => device.name === beat.input);
  return beat.input && !isThere ? [...options, [beat.input, `${beat.input} (not there)`]] : options;
}

/** The channels of the input to choose from: all, each, each pair; the ones set stay a choice. */
export function channelOptions(beat: BeatPage): Option[] {
  const count = beat.devices.find((device) => device.name === beat.input)?.channels ?? 0;
  const options: Option[] = [["", "all"]];
  for (let k = 1; k <= count; k++) options.push([`${k}`, `${k}`]);
  for (let k = 1; k < count; k += 2) options.push([`${k}-${k + 1}`, `${k} + ${k + 1}`]);
  return options.some(([value]) => value === beat.channels) ? options : [...options, [beat.channels, beat.channels]];
}

export function decibels(level: number): string {
  return `${level > 0 ? "+" : ""}${Math.round(level)} dB`;
}
