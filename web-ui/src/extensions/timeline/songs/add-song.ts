import type { SongFile } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import type { Editor } from "../editor/editor.ts";
import { freshSongId, isReady, newSong, withSong } from "../model/songs/songs.ts";
import { placeAt, type AddPlace } from "../library/add-scene.ts";
import { songTileContent } from "./song-library.ts";
import type { LinkedSongs } from "./linked/linked-songs.ts";
import type { UploadSong } from "./upload-song.ts";
import type { WaitingSongs } from "./waiting-songs.ts";

/** What a song is added with. */
export interface SongAdding {
  readonly editor: Editor;
  readonly window: AppWindow;
  readonly upload: UploadSong;
  readonly linked: LinkedSongs;
  readonly waiting: WaitingSongs;
}

/** Adds a song at `time`: another sound file, one of a linked folder, or one the timeline has already. With none there, the file
 *  picker opens at once. */
export function addSong({ editor, window, upload, linked }: SongAdding, { anchor, time, x }: Omit<AddPlace, "target">): void {
  const { session, view, songFiles } = editor;
  const files = songFiles.filter(isReady);
  if (!files.length && !linked.isAny) return upload.pick(time);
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
  const browse = () => {
    window.closeFlyout();
    linked.open({ anchor, time, x });
  };
  const row = (file: SongFile) => html`<button class="song-tile song-tile--choice" onclick=${() => choose(file)}>${songTileContent(file)}</button>`;
  const another = html`<button class="song-tile song-tile--choice song-tile--another" onclick=${pick}>＋ sound file…</button>`;
  const folders = html`<button class="song-tile song-tile--choice song-tile--another" onclick=${browse}>linked folders…</button>`;
  placeAt(window.openFlyout(anchor, html`<div><h4>Song</h4>${another}${folders}${files.map(row)}</div>`), x);
}
