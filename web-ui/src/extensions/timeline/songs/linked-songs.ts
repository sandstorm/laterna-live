import { html } from "../../../hosts/dom/dom.ts";
import { LinkedFolders, type FolderServer } from "../../../hosts/linked-folders/linked-folders.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import type { Editor } from "../editor/editor.ts";
import { placeAt, type AddPlace } from "../library/add-scene.ts";
import type { WaitingSongs } from "./waiting-songs.ts";
import "./linked-songs.css";

/** Where a file goes that is chosen. */
type LinkedPlace = Omit<AddPlace, "target">;

interface LinkedParts {
  readonly editor: Editor;
  readonly window: AppWindow;
  readonly waiting: WaitingSongs;
  readonly server: FolderServer;
}

/** The linked folders in a flyout: a file chosen there goes into the open timeline. */
export class LinkedSongs {
  readonly #parts: LinkedParts;
  readonly #folders: LinkedFolders;
  readonly #content: HTMLElement;
  #place: LinkedPlace | null = null;

  constructor(parts: LinkedParts) {
    this.#parts = parts;
    const { editor, window, server } = parts;
    this.#folders = new LinkedFolders({ show: editor.show, server, choose: (file) => this.#choose(file), say: (message) => window.showMessage(message) });
    this.#content = html`<div class="linked-songs">${this.#folders.element}</div>`;
  }

  open(place: LinkedPlace): void {
    const flyout = this.#parts.window.openFlyout(place.anchor, this.#content);
    if (!flyout) return;
    this.#place = place;
    placeAt(flyout, place.x);
    void this.#folders.open().then(() => {
      flyout.place();
      placeAt(flyout, place.x);
      this.#folders.focusSearch();
    });
    flyout.onDidClose(() => (this.#place = null));
  }

  /** After the show's state changed: a folder may have been linked or unlinked. */
  follow(): void {
    this.#folders.follow();
  }

  #choose(file: string): void {
    const { editor, window, waiting } = this.#parts;
    const { scene } = editor.view.now;
    const place = this.#place;
    window.closeFlyout();
    if (!scene || !place) return;
    editor.show.send({ timeline: scene, do: "addSongFile", file });
    waiting.add({ scene, files: [file], time: place.time });
    waiting.placeReady();
  }
}
