import type { SongFile } from "../../../generated/index.ts";
import { classes, html, morphChildren } from "../../../hosts/dom/dom.ts";
import { BuiltFrom } from "../built-from.ts";
import type { Editor } from "../editor/editor.ts";
import { isReady } from "../model/songs/songs.ts";
import { timeText } from "../transport/transport.ts";
import { fileName } from "./file-name.ts";
import type { UploadSong } from "./upload-song.ts";
import "./song-library.css";

/** Drags the sound file pressed with `down` into the tracks; `ghost` is under the pointer until it is over them. */
export type DragFile = (down: PointerEvent, file: SongFile, ghost: HTMLElement) => void;

/** The sound files beside the open timeline as tiles, to be dragged into the tracks; before them the one that brings in another file. */
export class SongLibrary {
  readonly element = html`<div class="song-library"></div>`;
  readonly #editor: Editor;
  readonly #drag: DragFile;
  readonly #upload: UploadSong;
  readonly #from = new BuiltFrom();

  constructor(editor: Editor, upload: UploadSong, drag: DragFile) {
    this.#editor = editor;
    this.#upload = upload;
    this.#drag = drag;
  }

  draw(): void {
    const { songFiles, session } = this.#editor;
    if (!this.#from.isOutdated(JSON.stringify(songFiles), session.isEditable, this.#upload.isRunning)) return;
    morphChildren(this.element, [this.#upload.button(), ...songFiles.map((file) => this.#tile(file))]);
  }

  #tile(file: SongFile): HTMLElement {
    const press = (event: PointerEvent) => {
      if (event.button !== 0 || !isReady(file) || !this.#editor.session.isEditable) return;
      this.#drag(event, file, html`<div class="song-tile song-tile--ghost">${songTileContent(file)}</div>`);
    };
    const look = classes("song-tile", !isReady(file) && "song-tile--waiting", file.error && "song-tile--failed");
    return html`<div class=${look} title=${file.error ?? `${file.file}: drag it into the tracks`} onpointerdown=${press}>${songTileContent(file)}</div>`;
  }
}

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
