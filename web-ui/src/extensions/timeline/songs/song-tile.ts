import type { SongFile } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import { timeText } from "../model/transport/time-text.ts";
import { fileName } from "../../../core/sound-files/sound-files.ts";
import "./song-tile.css";

/** A sound file's name, and how long and fast it is, or what it waits for. */
export function songTileContent(file: SongFile): HTMLElement[] {
  return [html`<b class="song-tile__name">${fileName(file.file)}</b>`, html`<span class="song-tile__facts">${facts(file)}</span>`];
}

function facts({ error, seconds, looking, beat }: SongFile): string {
  if (error) return "cannot be read";
  if (seconds === null) return "is read…";
  const length = timeText(seconds).replace(/\..*$/, "");
  if (looking) return `${length} · finding its beat…`;
  return `${length} · ${beat ? `${beat.bpm.toFixed(1)} bpm` : "no clear beat"}`;
}
