import type { Controls } from "../../../hosts/controls/controls.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import { ClipStrip } from "../clip-strip/clip-strip.ts";
import type { Editor } from "../editor/editor.ts";
import type { FolderServer } from "../../../hosts/linked-folders/linked-folders.ts";
import { LinkedSongs } from "../songs/linked-songs.ts";
import { SongStrip } from "../songs/song-strip.ts";
import { takeDroppedFiles } from "../songs/drop-files.ts";
import { UploadSong } from "../songs/upload-song.ts";
import { WaitingSongs } from "../songs/waiting-songs.ts";
import { SceneView } from "../scene-view/scene-view.ts";
import { SourceTapeView } from "../source-tape/source-tape-view.ts";
import { TracksView } from "../tracks/tracks-view.ts";
import { TimelineList } from "./timeline-list.ts";
import { Toolbar } from "./toolbar.ts";
import { ValuesPanel } from "./values-panel.ts";
import "./timelines-screen.css";

/** The screen: which timeline is open, what plays it, the values of what is selected, the tracks. */
export class TimelinesScreen {
  readonly #editor: Editor;
  readonly #list: TimelineList;
  readonly #toolbar: Toolbar;
  readonly #error = html`<div class="timelines__error"></div>`;
  readonly #songStrip: SongStrip;
  readonly #strip: ClipStrip;
  /** The 3D view of a camera clip, beside its values. */
  readonly sceneView: SceneView;
  readonly #tape: SourceTapeView;
  readonly #values: ValuesPanel;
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
    this.#toolbar = new Toolbar(editor, { by: (factor) => this.#tracks.zoom(factor), fitSelected: () => this.#tracks.fitSelected() });
    this.#songStrip = new SongStrip(editor);
    this.sceneView = new SceneView(editor);
    this.#strip = new ClipStrip(editor, controls, this.sceneView.toggle);
    this.#tape = new SourceTapeView(editor);
    const beside = html`<div class="timelines__beside">${this.sceneView.element}${this.#strip.element}</div>`;
    this.#values = new ValuesPanel(beside, this.#songStrip.element, this.#tape.element);
    controls.onDidRegister(() => this.#strip.forget());
    this.element = html`<div class="timelines">
      <div class="timelines__head">${this.#list.element}${this.#toolbar.element}</div>${this.#error}${this.#values.element}${this.#values.divider}${this.#tracks.element}${this.#upload.element}
    </div>`;
    takeDroppedFiles(this.element, {
      upload: this.#upload,
      timeAt: (event) => this.#tracks.songTimeAt(event) ?? (editor.canEditSongs ? editor.playhead : null),
      isOpen: () => editor.view.now.scene !== null,
      say,
    });
  }

  /** The selected clip or song fills the view. */
  fitSelected(): void {
    this.#tracks.fitSelected();
  }

  /** All of it in view. */
  fitAll(): void {
    this.#tracks.zoom(0);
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
    for (const element of [this.#values.element, this.#values.divider, this.#tracks.element]) element.hidden = !isOpen;
    this.#list.draw();
    this.#toolbar.draw();
    const error = session.state?.error;
    this.#error.textContent = error ? `Its file cannot be read, so it cannot be changed here: ${error}` : "";
    if (isOpen) for (const part of [this.#strip, this.#songStrip, this.#tracks, this.#tape]) part.draw();
    this.#drawSourceMode(isOpen);
  }

  /** (Source mode: the source tape over the tracks, as in Resolve; the clip's or song's values again in Timeline mode) */
  #drawSourceMode(isOpen: boolean): void {
    const isSource = this.#editor.view.now.source !== null;
    if (isOpen && isSource) for (const strip of [this.#strip, this.#songStrip]) strip.element.hidden = true;
    this.sceneView.draw(isOpen && !isSource && !this.#editor.selectedSong);
  }

  /** The time goes on between two states. */
  tick(): void {
    if (!this.#editor.session.state?.playing) return;
    this.#toolbar.syncTime();
    this.#tracks.movePlayhead();
    if (this.sceneView.isShown) this.sceneView.draw(true);
  }
}
