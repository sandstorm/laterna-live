import type { Reply, SongFolder } from "../../../../generated/index.ts";
import type { Interruption } from "../../../../core/interruption/interruption.ts";
import { classes, html, morphChildren } from "../../../../hosts/dom/dom.ts";
import { confirmInterruption } from "../../../../hosts/dialog/dialog.ts";
import type { AppWindow } from "../../../../hosts/window/window.ts";
import type { Editor } from "../../editor/editor.ts";
import { placeAt, type AddPlace } from "../../library/add-scene.ts";
import { fileName } from "../file-name.ts";
import type { WaitingSongs } from "../waiting-songs.ts";
import { found } from "./search.ts";
import "./linked-songs.css";

export interface FolderServer {
  folders(): Promise<SongFolder[]>;
  link(folder: string): Promise<Reply>;
}

/** Where a file goes that is chosen; `time` null: only into the library. */
export type LinkedPlace = Omit<AddPlace, "target" | "time"> & { readonly time: number | null };

interface LinkedParts {
  readonly editor: Editor;
  readonly window: AppWindow;
  readonly waiting: WaitingSongs;
  readonly server: FolderServer;
}

/** The sound files in linked folders: a list to search and choose from; folders are linked and unlinked there too. */
export class LinkedSongs {
  readonly #parts: LinkedParts;
  readonly #list = html`<div class="linked-songs__list"></div>`;
  readonly #search: HTMLInputElement;
  readonly #content: HTMLElement;
  #folders: SongFolder[] = [];
  /** The folders' names as they were asked about last. */
  #asked = "";
  #place: LinkedPlace | null = null;

  constructor(parts: LinkedParts) {
    this.#parts = parts;
    this.#search = html<HTMLInputElement>`<input class="field linked-songs__field" type="search" placeholder="search" aria-label="search the linked folders" autocapitalize="off" autocorrect="off" spellcheck="false" oninput=${() => this.#draw()}>`;
    const typed = html<HTMLInputElement>`<input class="field linked-songs__field" placeholder="~/Music/set" aria-label="folder to link" autocapitalize="off" autocorrect="off" spellcheck="false">`;
    const link = () => void this.#link(typed);
    typed.addEventListener("keydown", (event) => event.key === "Enter" && link());
    this.#content = html`<div class="linked-songs">
      ${this.#search}${this.#list}
      <div class="linked-songs__link">${typed}<button class="linked-songs__button" onclick=${link}>link folder</button></div>
    </div>`;
  }

  /** Whether any folder is linked. */
  get isAny(): boolean {
    return this.#names.length > 0;
  }

  open(place: LinkedPlace): void {
    const flyout = this.#parts.window.openFlyout(place.anchor, this.#content);
    if (!flyout) return;
    this.#place = place;
    this.#search.value = "";
    this.#draw();
    placeAt(flyout, place.x);
    const { isAny } = this;
    void this.#load().then(() => {
      flyout.place();
      placeAt(flyout, place.x);
      if (isAny && this.#content.isConnected) this.#search.focus({ preventScroll: true });
    });
    flyout.onDidClose(() => (this.#place = null));
  }

  /** After the show's state changed: a folder may have been linked or unlinked. */
  follow(): void {
    if (this.#place && this.#asked !== JSON.stringify(this.#names)) void this.#load();
  }

  get #names(): string[] {
    return this.#parts.editor.show.state.sound.folders;
  }

  async #load(): Promise<void> {
    const asked = JSON.stringify(this.#names);
    this.#asked = asked;
    try {
      const folders = await this.#parts.server.folders();
      // (another answer is on its way)
      if (this.#asked !== asked) return;
      this.#folders = folders;
      this.#draw();
    } catch (error) {
      this.#say(error);
    }
  }

  async #link(field: HTMLInputElement): Promise<void> {
    if (!field.value.trim()) return;
    try {
      const { ok, error } = await this.#parts.server.link(field.value);
      if (ok) field.value = "";
      else this.#say(error);
    } catch (error) {
      this.#say(error);
    }
  }

  #say(error: unknown): void {
    this.#parts.window.showMessage(`linked folders: ${error instanceof Error ? error.message : error}`);
  }

  #draw(): void {
    const { shown, more } = found(this.#folders, this.#search.value);
    this.#search.hidden = !this.#folders.some(({ files }) => files?.length);
    morphChildren(this.#list, [
      ...shown.flatMap(({ folder, files }) => [this.#head(folder), ...files.map((file) => this.#row(folder, file))]),
      ...(more ? [html`<div class="linked-songs__more">+ ${more}</div>`] : []),
    ]);
  }

  #head(folder: SongFolder): HTMLElement {
    const look = classes("linked-songs__head", !folder.files && "linked-songs__head--missing");
    return html`<div class=${look}>
      <div class="linked-songs__folder"><b>${folder.name}</b> <span class="linked-songs__path">${folder.files ? folder.path : `not found: ${folder.path}`}</span></div>
      <button class="linked-songs__button" aria-label=${`unlink ${folder.name}`} onclick=${() => void this.#unlink(folder)}>unlink</button>
    </div>`;
  }

  #row(folder: SongFolder, file: string): HTMLElement {
    const below = file.includes("/") ? file.slice(0, file.lastIndexOf("/")) : "";
    return html`<button class="linked-songs__row" onclick=${() => this.#choose(`${folder.name}/${file}`)}>
      <span class="linked-songs__name">${fileName(file)}</span><span class="linked-songs__path">${below}</span>
    </button>`;
  }

  #choose(file: string): void {
    const { editor, window, waiting } = this.#parts;
    const { scene } = editor.view.now;
    const place = this.#place;
    window.closeFlyout();
    if (!scene || !place) return;
    editor.show.send({ timeline: scene, do: "addSongFile", file });
    if (place.time !== null) waiting.add({ scene, files: [file], time: place.time });
    waiting.placeReady();
  }

  async #unlink(folder: SongFolder): Promise<void> {
    if (folder.used.length && !(await confirmInterruption(this.#content, this.#unlinking(folder)))) return;
    this.#parts.editor.show.send({ do: "unlinkSongFolder", name: folder.name });
  }

  #unlinking({ name, used }: SongFolder): Interruption {
    const { show, timelines } = this.#parts.editor.show.state;
    const onAir = timelines.filter((timeline) => timeline.onAir).map(({ scene }) => show.scenes.find(({ id }) => id === scene)?.name ?? scene);
    return { question: `Unlink ${name}?`, effects: [`Its songs are no longer heard in ${used.join(", ")}.`], onAir: used.filter((timeline) => onAir.includes(timeline)), confirm: "unlink" };
  }
}
