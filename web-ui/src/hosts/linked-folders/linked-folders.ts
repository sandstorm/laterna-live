import type { Reply, SongFolder } from "../../generated/index.ts";
import type { Interruption } from "../../core/interruption/interruption.ts";
import type { Show } from "../../core/show/show.ts";
import { fileName } from "../../core/sound-files/sound-files.ts";
import { getJson, postJson } from "../connection/connection.ts";
import { confirmInterruption } from "../dialog/dialog.ts";
import { classes, html, morphChildren } from "../dom/dom.ts";
import { found } from "./search.ts";
import "./linked-folders.css";

export interface FolderServer {
  folders(): Promise<SongFolder[]>;
  link(folder: string): Promise<Reply>;
}

/** The switcher. */
export const folderServer: FolderServer = {
  folders: () => getJson<SongFolder[]>("/api/song-folders"),
  link: (folder) => postJson<Reply>("/api/song-folders", folder),
};

interface FolderPorts {
  readonly show: Show;
  readonly server: FolderServer;
  /** `file`: `<folder>/<path in there>`. */
  choose(file: string): void;
  /** A whole folder can be the playlist: the one that is (null: none), and another one; also called for a folder just linked. */
  readonly playlist?: { current(): string | null; choose(folder: SongFolder): void };
  say(message: string): void;
}

/** The sound files in linked folders: a list to search and choose from; folders are linked and unlinked there too. */
export class LinkedFolders {
  readonly #ports: FolderPorts;
  readonly #list = html`<div class="linked-folders__list"></div>`;
  readonly #search: HTMLInputElement;
  readonly element: HTMLElement;
  #folders: SongFolder[] = [];
  /** The folders there were when one was linked here: the new one becomes the playlist. */
  #before: readonly string[] | null = null;
  /** The folders' names as they were asked about last. */
  #asked = "";

  constructor(ports: FolderPorts) {
    this.#ports = ports;
    this.#search = html<HTMLInputElement>`<input class="field linked-folders__field" type="search" placeholder="search" aria-label="search the linked folders" autocapitalize="off" autocorrect="off" spellcheck="false" oninput=${() => this.#draw()}>`;
    const typed = html<HTMLInputElement>`<input class="field linked-folders__field" placeholder="~/Music/set" aria-label="folder to link" autocapitalize="off" autocorrect="off" spellcheck="false">`;
    const link = () => void this.#link(typed);
    typed.addEventListener("keydown", (event) => event.key === "Enter" && link());
    this.element = html`<div class="linked-folders">
      ${this.#search}${this.#list}
      <div class="linked-folders__link">${typed}<button class="linked-folders__button" onclick=${link}>link folder</button></div>
    </div>`;
  }

  /** Whether any folder is linked. */
  get isAny(): boolean {
    return this.#names.length > 0;
  }

  /** It is seen from now on: reads the folders again, without a search. */
  async open(): Promise<void> {
    this.#search.value = "";
    this.#draw();
    await this.#load();
  }

  focusSearch(): void {
    if (this.isAny && this.element.isConnected) this.#search.focus({ preventScroll: true });
  }

  /** After the show's state changed: a folder may have been linked or unlinked. */
  follow(): void {
    if (!this.element.isConnected) return;
    if (this.#asked === JSON.stringify(this.#names)) this.#draw();
    else void this.#load();
  }

  get #names(): string[] {
    return this.#ports.show.state.sound.folders;
  }

  async #load(): Promise<void> {
    const asked = JSON.stringify(this.#names);
    this.#asked = asked;
    try {
      const folders = await this.#ports.server.folders();
      // (another answer is on its way)
      if (this.#asked !== asked) return;
      this.#folders = folders;
      this.#playLinked();
      this.#draw();
    } catch (error) {
      this.#say(error);
    }
  }

  #playLinked(): void {
    const before = this.#before;
    const linked = before && this.#folders.find(({ name }) => !before.includes(name));
    if (!linked) return;
    this.#before = null;
    if (linked.files?.length) this.#ports.playlist?.choose(linked);
  }

  async #link(field: HTMLInputElement): Promise<void> {
    if (!field.value.trim()) return;
    this.#before = [...this.#names];
    try {
      const { ok, error } = await this.#ports.server.link(field.value);
      if (ok) field.value = "";
      else {
        this.#before = null;
        this.#say(error);
      }
    } catch (error) {
      this.#before = null;
      this.#say(error);
    }
  }

  #say(error: unknown): void {
    this.#ports.say(`linked folders: ${error instanceof Error ? error.message : error}`);
  }

  #draw(): void {
    const { shown, more } = found(this.#folders, this.#search.value);
    this.#search.hidden = !this.#folders.some(({ files }) => files?.length);
    morphChildren(this.#list, [
      ...shown.flatMap(({ folder, files }) => [this.#head(folder), ...files.map((file) => this.#row(folder, file))]),
      ...(more ? [html`<div class="linked-folders__more">+ ${more}</div>`] : []),
    ]);
  }

  #head(folder: SongFolder): HTMLElement {
    const look = classes("linked-folders__head", !folder.files && "linked-folders__head--missing");
    return html`<div class=${look}>
      <div class="linked-folders__folder"><b>${folder.name}</b> <span class="linked-folders__path">${folder.files ? folder.path : `not found: ${folder.path}`}</span></div>
      ${this.#playlistButton(folder)}
      <button class="linked-folders__button" aria-label=${`unlink ${folder.name}`} onclick=${() => void this.#unlink(folder)}>unlink</button>
    </div>`;
  }

  #playlistButton(folder: SongFolder): HTMLElement | null {
    const { playlist } = this.#ports;
    if (!playlist || !folder.files?.length) return null;
    const isIt = playlist.current() === folder.name;
    return html<HTMLElement>`<button class=${classes("linked-folders__button", isIt && "linked-folders__button--on")} aria-pressed=${String(isIt)} onclick=${() => playlist.choose(folder)}>Playlist</button>`;
  }

  #row(folder: SongFolder, file: string): HTMLElement {
    const below = file.includes("/") ? file.slice(0, file.lastIndexOf("/")) : "";
    return html`<button class="linked-folders__row" onclick=${() => this.#ports.choose(`${folder.name}/${file}`)}>
      <span class="linked-folders__name">${fileName(file)}</span><span class="linked-folders__path">${below}</span>
    </button>`;
  }

  async #unlink(folder: SongFolder): Promise<void> {
    if (folder.used.length && !(await confirmInterruption(this.element, this.#unlinking(folder)))) return;
    this.#ports.show.send({ do: "unlinkSongFolder", name: folder.name });
  }

  #unlinking({ name, used }: SongFolder): Interruption {
    const { show, timelines } = this.#ports.show.state;
    const onAir = timelines.filter((timeline) => timeline.onAir).map(({ scene }) => show.scenes.find(({ id }) => id === scene)?.name ?? scene);
    return { question: `Unlink ${name}?`, effects: [`Its songs are no longer heard in ${used.join(", ")}.`], onAir: used.filter((timeline) => onAir.includes(timeline)), confirm: "unlink" };
  }
}
