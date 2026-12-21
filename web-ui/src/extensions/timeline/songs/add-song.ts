import type { SongFile } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import type { Editor } from "../editor/editor.ts";
import { freshSongId, isReady, newSong, withSong } from "../model/songs/songs.ts";
import { placeAt, type AddPlace } from "../library/add-scene.ts";
import { songTileContent } from "./song-library.ts";

/** Opens the list of the sound files beside the timeline at the place: the one chosen becomes a song at `time`. */
export function addSong(editor: Editor, window: AppWindow, { anchor, time, x }: Omit<AddPlace, "target">): void {
  const { session, view, songFiles } = editor;
  const choose = (file: SongFile) => {
    window.closeFlyout();
    if (!session.timeline) return;
    const id = freshSongId(session.timeline);
    session.change((before) => withSong(before, newSong(id, file, time)));
    view.selectSong(id);
  };
  const row = (file: SongFile) => html`<button class="song-tile song-tile--choice" onclick=${() => choose(file)}>${songTileContent(file)}</button>`;
  const files = songFiles.filter(isReady);
  const none = html`<p>No sound file is ready: bring one in with “＋ sound file” above the tracks, or put it into the timeline's folder.</p>`;
  placeAt(window.openFlyout(anchor, html`<div><h4>Song</h4>${files.length ? files.map(row) : none}</div>`), x);
}
