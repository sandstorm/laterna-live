import type { Controls } from "../../../hosts/controls/controls.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import { ClipStrip } from "../clip-strip/clip-strip.ts";
import type { Editor } from "../editor/editor.ts";
import { SceneLibrary } from "../library/scene-library.ts";
import { LinkedSongs, type FolderServer } from "../songs/linked/linked-songs.ts";
import { SongLibrary } from "../songs/song-library.ts";
import { SongStrip } from "../songs/song-strip.ts";
import { takeDroppedFiles } from "../songs/drop-files.ts";
import { UploadSong } from "../songs/upload-song.ts";
import { WaitingSongs } from "../songs/waiting-songs.ts";
import { TracksView } from "../tracks/tracks-view.ts";
import { TimelineList } from "./timeline-list.ts";
import { Toolbar } from "./toolbar.ts";
import "./timelines-screen.css";

/** The screen: which timeline is open, what plays it, the sound files and scenes, what is selected, the tracks. */
export class TimelinesScreen {
  readonly #editor: Editor;
  readonly #list: TimelineList;
  readonly #toolbar: Toolbar;
  readonly #error = html`<div class="timelines__error"></div>`;
  readonly #scenes: SceneLibrary;
  readonly #songs: SongLibrary;
  readonly #library: HTMLElement;
  readonly #songStrip: SongStrip;
  readonly #strip: ClipStrip;
  readonly #tracks: TracksView;
  readonly #upload: UploadSong;
  readonly #linked: LinkedSongs;
  readonly #waiting: WaitingSongs;
  readonly element: HTMLElement;
  /** Drawn right now; asked for again meanwhile (drawing opens a timeline, or ends what is in hand). */
  #isDrawing = false;
  #isAskedAgain = false;

  constructor(editor: Editor, window: AppWindow, { controls, server }: { controls: Controls; server: FolderServer }) {
    this.#editor = editor;
    const say = (message: string) => window.showMessage(message);
    this.#waiting = new WaitingSongs(editor, say);
    this.#upload = new UploadSong(editor, { say, changed: () => this.draw(), waiting: this.#waiting });
    this.#linked = new LinkedSongs({ editor, window, waiting: this.#waiting, server });
    this.#tracks = new TracksView({ editor, window, upload: this.#upload, linked: this.#linked, waiting: this.#waiting });
    this.#list = new TimelineList(editor, window);
    this.#toolbar = new Toolbar(editor, (factor) => this.#tracks.zoom(factor));
    this.#scenes = new SceneLibrary(editor, this.#tracks.dragScene);
    this.#songs = new SongLibrary(editor, { upload: this.#upload, linked: this.#linked }, this.#tracks.dragFile);
    this.#library = html`<div class="timelines__library">${this.#songs.element}${this.#scenes.element}</div>`;
    this.#songStrip = new SongStrip(editor);
    this.#strip = new ClipStrip(editor, controls);
    controls.onDidRegister(() => this.#strip.forget());
    this.element = html`<div class="timelines">
      ${this.#list.element}${this.#toolbar.element}${this.#error}${this.#library}${this.#strip.element}${this.#songStrip.element}${this.#tracks.element}${this.#upload.element}
    </div>`;
    takeDroppedFiles(this.element, {
      upload: this.#upload,
      timeAt: (event) => this.#tracks.songTimeAt(event),
      isOpen: () => editor.view.now.scene !== null,
      say,
    });
  }

  draw(): void {
    this.#isAskedAgain = this.#isDrawing;
    if (this.#isDrawing) return;
    this.#isDrawing = true;
    try {
      this.#drawAll();
    } finally {
      this.#isDrawing = false;
    }
    if (this.#isAskedAgain) this.draw();
  }

  #drawAll(): void {
    const { session, view } = this.#editor;
    this.#list.choose();
    session.follow(view.now.scene);
    this.#waiting.placeReady();
    this.#linked.follow();
    const isOpen = view.now.scene !== null;
    for (const element of [this.#library, this.#strip.element, this.#songStrip.element, this.#tracks.element]) element.hidden = !isOpen;
    this.#list.draw();
    this.#toolbar.draw();
    const error = session.state?.error;
    this.#error.textContent = error ? `Its file cannot be read, so it cannot be changed here: ${error}` : "";
    if (isOpen) for (const part of [this.#songs, this.#scenes, this.#strip, this.#songStrip, this.#tracks]) part.draw();
  }

  /** The time goes on between two states. */
  tick(): void {
    if (!this.#editor.session.state?.playing) return;
    this.#toolbar.syncTime();
    this.#tracks.movePlayhead();
  }
}
