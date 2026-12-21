import type { Editor } from "../editor/editor.ts";
import { endOf } from "../model/tracks/room.ts";
import { freshSongId, isReady, newSong, withSong } from "../model/songs/songs.ts";

/** Sound files that become songs, one after the other from `time` on, each as soon as the show has read it. */
export interface WaitingBatch {
  readonly scene: string;
  readonly files: readonly string[];
  readonly time: number;
}

/** The sound files a place in the timeline was chosen for before the show had read them. */
export class WaitingSongs {
  readonly #editor: Editor;
  readonly #say: (message: string) => void;
  #all: WaitingBatch[] = [];

  constructor(editor: Editor, say: (message: string) => void) {
    this.#editor = editor;
    this.#say = say;
  }

  /** Those of the open timeline. */
  get here(): readonly WaitingBatch[] {
    return this.#all.filter(({ scene }) => scene === this.#editor.view.now.scene);
  }

  add(batch: WaitingBatch): void {
    this.#all.push(batch);
  }

  /** Files the show has read meanwhile become songs. */
  placeReady(): void {
    const { session, view } = this.#editor;
    for (const batch of this.here) {
      const [name, ...files] = batch.files;
      const file = this.#editor.songFiles.find((each) => each.file === name);
      if (file?.error) {
        this.#say(`${name}: ${file.error}`);
        this.#replace(batch, { ...batch, files });
      } else if (file && isReady(file) && session.timeline && session.isEditable) {
        const song = newSong(freshSongId(session.timeline), file, batch.time);
        // (first, for a change draws, and that comes here again)
        this.#replace(batch, { ...batch, files, time: endOf(song) });
        session.change((before) => withSong(before, song));
        view.selectSong(song.id);
      }
    }
  }

  #replace(batch: WaitingBatch, by: WaitingBatch): void {
    this.#all = this.#all.map((each) => (each === batch ? by : each)).filter(({ files }) => files.length);
  }
}
