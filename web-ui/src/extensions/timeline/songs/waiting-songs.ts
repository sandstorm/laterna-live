import type { Editor } from "../editor/editor.ts";
import { endOf } from "../model/tracks/room.ts";
import { freshSongId, isReady, newSong, withSong } from "../model/songs/songs.ts";

/** How long a file may be unknown to the show before it is given up (ms): the show did not take it. */
const LONGEST_UNKNOWN_MS = 30_000;

/** Sound files that become songs, one after the other from `time` on, each as soon as the show has read it. */
export interface WaitingBatch {
  readonly scene: string;
  readonly files: readonly string[];
  readonly time: number;
}

/** The sound files a place in the timeline was chosen for before the show had read them. Given up, and said, when the timeline
 *  goes on air meanwhile (the place may hold something else by the time it is unlocked), or when the show does not know a file
 *  after a while. */
export class WaitingSongs {
  readonly #editor: Editor;
  readonly #say: (message: string) => void;
  #all: WaitingBatch[] = [];
  /** when each batch's first file was chosen, or its turn came */
  readonly #since = new WeakMap<WaitingBatch, number>();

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
    this.#since.set(batch, Date.now());
  }

  /** Files the show has read meanwhile become songs. */
  placeReady(): void {
    const { session, view } = this.#editor;
    for (const batch of this.here) {
      const [name, ...files] = batch.files;
      const file = this.#editor.songFiles.find((each) => each.file === name);
      const givenUp = this.#whyGivenUp(batch, !!file);
      if (givenUp) {
        this.#say(`not placed: ${batch.files.join(", ")}: ${givenUp}`);
        this.#replace(batch, { ...batch, files: [] });
      } else if (file?.error) {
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

  /** Why `batch` is not placed any more; null: it waits on. `isKnown`: the show knows its first file. */
  #whyGivenUp(batch: WaitingBatch, isKnown: boolean): string | null {
    if (this.#editor.session.state?.locked) return "the timeline is on air";
    const isLong = Date.now() - (this.#since.get(batch) ?? 0) > LONGEST_UNKNOWN_MS;
    return !isKnown && isLong ? "the show did not take it" : null;
  }

  #replace(batch: WaitingBatch, by: WaitingBatch): void {
    this.#since.set(by, Date.now());
    this.#all = this.#all.map((each) => (each === batch ? by : each)).filter(({ files }) => files.length);
  }
}
