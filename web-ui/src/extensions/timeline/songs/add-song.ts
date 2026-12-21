import type { SongFile } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import type { Editor } from "../editor/editor.ts";
import { freshSongId, isReady, newSong, withSong } from "../model/songs/songs.ts";
import { placeAt, type AddPlace } from "../library/add-scene.ts";
import { songTileContent } from "./song-library.ts";
import type { UploadSong } from "./upload-song.ts";

/** What a song is added with. */
export interface SongAdding {
  readonly editor: Editor;
  readonly window: AppWindow;
  readonly upload: UploadSong;
}

/** Adds a song at `time`: another sound file, or one that is beside the timeline already. With none there, the file picker opens at once. */
export function addSong({ editor, window, upload }: SongAdding, { anchor, time, x }: Omit<AddPlace, "target">): void {
  const { session, view, songFiles } = editor;
  const files = songFiles.filter(isReady);
  if (!files.length) return upload.pick(time);
  const choose = (file: SongFile) => {
    window.closeFlyout();
    if (!session.timeline) return;
    const id = freshSongId(session.timeline);
    session.change((before) => withSong(before, newSong(id, file, time)));
    view.selectSong(id);
  };
  const pick = () => {
    window.closeFlyout();
    upload.pick(time);
  };
  const row = (file: SongFile) => html`<button class="song-tile song-tile--choice" onclick=${() => choose(file)}>${songTileContent(file)}</button>`;
  const another = html`<button class="song-tile song-tile--choice song-tile--another" onclick=${pick}>＋ sound file…</button>`;
  placeAt(window.openFlyout(anchor, html`<div><h4>Song</h4>${another}${files.map(row)}</div>`), x);
}
