import type { Show } from "../../core/show/show.ts";
import { html } from "../../hosts/dom/dom.ts";
import { LinkedFolders, type FolderServer } from "../../hosts/linked-folders/linked-folders.ts";
import { sendSoundFile, soundFilePicker } from "../../hosts/sound-files/sound-files.ts";

interface AddPorts {
  readonly show: Show;
  readonly server: FolderServer;
  say(message: string): void;
  readonly send?: typeof sendSoundFile;
}

/** Brings songs into the playlist: from linked folders, or a sound file of this computer or iPad. */
export class AddSongs {
  readonly #ports: AddPorts;
  readonly #folders: LinkedFolders;
  readonly #button: HTMLButtonElement;
  readonly element: HTMLElement;

  constructor(ports: AddPorts) {
    this.#ports = ports;
    this.#folders = new LinkedFolders({ ...ports, choose: (file) => this.#add([file]) });
    const picker = soundFilePicker((files) => void this.upload(files));
    this.#button = html<HTMLButtonElement>`<button class="add-songs__upload" onclick=${() => picker.click()}>upload</button>`;
    this.element = html`<div class="add-songs" hidden>${this.#button}${picker}${this.#folders.element}</div>`;
  }

  say(message: string): void {
    this.#ports.say(message);
  }

  /** Opens it, or closes it. */
  toggle(): void {
    this.element.hidden = !this.element.hidden;
    if (!this.element.hidden) void this.#folders.open().then(() => this.#folders.focusSearch());
  }

  /** After the show's state changed. */
  follow(): void {
    if (!this.element.hidden) this.#folders.follow();
  }

  /** `files` into the show's folder of music and to the end of the playlist, each as soon as it is there. */
  async upload(files: readonly File[]): Promise<void> {
    this.#button.disabled = true;
    this.#button.textContent = "uploading…";
    try {
      for (const file of files) this.#add([await (this.#ports.send ?? sendSoundFile)(null, file)]);
    } catch (error) {
      this.#ports.say(`upload: ${error instanceof Error ? error.message : error}`);
    }
    this.#button.disabled = false;
    this.#button.textContent = "upload";
  }

  #add(files: string[]): void {
    this.#ports.show.send({ do: "addSongs", files });
  }
}
