import type { Song, SongFile } from "../../../generated/index.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import { barNumber, barsOf } from "../model/songs/beats.ts";
import { fileName } from "../../../core/sound-files/sound-files.ts";
import "./song.css";

/** Between two numbers of bars at least (px). */
const NUMBERS_APART = 52;

/** How a song is drawn. */
export interface SongLook {
  readonly isSelected: boolean;
  readonly isLocked: boolean;
  /** What is known of its file (undefined: it is not there any more). */
  readonly file: SongFile | undefined;
  readonly wave: SVGElement;
  readonly pixelsPerSecond: number;
  /** Seconds as a width. */
  px(seconds: number): string;
}

/** A song on the songs' track: its waveform with the bars and their numbers, its name and tempo, and what is dragged to trim it (`data-part`). */
export function songBox(song: Song, { isSelected, isLocked, file, wave, pixelsPerSecond, px }: SongLook): HTMLElement {
  const problem = songProblem(file);
  const look = classes("song", isSelected && "song--selected", isLocked && "song--locked", problem && "song--missing");
  const numbers = barsOf(song, NUMBERS_APART / pixelsPerSecond).filter((at) => barNumber(song, at) > 0);
  return html`<div class=${look} data-song=${song.id} title=${problem ? `${song.file}: ${problem}` : song.file} style=${{ left: px(song.start), width: px(song.length) }}>
    ${wave}
    ${numbers.map((at) => html`<i class="song__number" style=${{ left: px(at) }}>${barNumber(song, at)}</i>`)}
    <b class="song__name">${fileName(song.file)}${problem ? ` · ${problem}` : ""}<span class="song__tempo">${tempoText(song.grid.bpm)} BPM</span></b>
    <i class="song__edge song__edge--start" data-part="start"></i><i class="song__edge song__edge--end" data-part="end"></i>
  </div>`;
}

/** Why a song is not heard (null: nothing is known against it). */
export function songProblem(file: SongFile | undefined): string | null {
  return file ? file.error : "its file is not there";
}

/** 128, 127.5: no more digits than it has. */
function tempoText(bpm: number): string {
  return String(Math.round(bpm * 10) / 10);
}
