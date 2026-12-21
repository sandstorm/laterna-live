import type { Song, SongFile } from "../../../generated/index.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import { fileName } from "./file-name.ts";
import "./song.css";

/** How a song is drawn. */
export interface SongLook {
  readonly isSelected: boolean;
  readonly isLocked: boolean;
  /** What is known of its file (undefined: it is not there any more). */
  readonly file: SongFile | undefined;
  readonly wave: SVGElement;
  /** Seconds as a width. */
  px(seconds: number): string;
}

/** A song on the songs' track: its waveform and name, and what is dragged to trim it (`data-part`). */
export function songBox(song: Song, { isSelected, isLocked, file, wave, px }: SongLook): HTMLElement {
  const problem = songProblem(file);
  const look = classes("song", isSelected && "song--selected", isLocked && "song--locked", problem && "song--missing");
  return html`<div class=${look} data-song=${song.id} title=${problem ? `${song.file}: ${problem}` : song.file} style=${{ left: px(song.start), width: px(song.length) }}>
    ${wave}
    <b class="song__name">${fileName(song.file)}${problem ? ` · ${problem}` : ""}</b>
    <i class="song__edge song__edge--start" data-part="start"></i><i class="song__edge song__edge--end" data-part="end"></i>
  </div>`;
}

/** Why a song is not heard (null: nothing is known against it). */
export function songProblem(file: SongFile | undefined): string | null {
  return file ? file.error : "its file is not there";
}
