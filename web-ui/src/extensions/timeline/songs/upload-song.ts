import { sendSoundFile, soundFilePicker } from "../../../hosts/sound-files/sound-files.ts";
import type { Editor } from "../editor/editor.ts";
import type { WaitingSongs } from "./waiting-songs.ts";

/** Sends a sound file into the folder of the timeline `scene`; its name there. */
export type SendSong = (scene: string, file: File) => Promise<string>;

interface UploadPorts {
  say(message: string): void;
  /** What is shown of it is another now. */
  changed(): void;
  /** Takes those that become songs. */
  readonly waiting: WaitingSongs;
  readonly send?: SendSong;
}

/** Brings sound files into the open timeline's folder, and into the timeline too where a place was chosen first. */
export class UploadSong {
  readonly #editor: Editor;
  readonly #ports: UploadPorts;
  /** The file picker; it has to be in the page. */
  readonly element: HTMLInputElement;
  /** Where the files picked next become songs; null: they only go into the folder. */
  #time: number | null = null;
  isRunning = false;

  constructor(editor: Editor, ports: UploadPorts) {
    this.#editor = editor;
    this.#ports = ports;
    this.element = soundFilePicker((files) => void this.bringIn(files, this.#time));
  }

  /** Opens the file picker; the files become songs from `time` on (null: they only go into the folder). */
  pick(time: number | null): void {
    this.#time = time;
    this.element.click();
  }

  /** `files` into the open timeline's folder, and from `time` on into the timeline. */
  async bringIn(files: readonly File[], time: number | null): Promise<void> {
    const { scene } = this.#editor.view.now;
    if (!scene || !files.length) return;
    this.#set(true);
    const names: string[] = [];
    try {
      for (const file of files) names.push(await (this.#ports.send ?? sendSoundFile)(scene, file));
    } catch (error) {
      this.#ports.say(`upload: ${error instanceof Error ? error.message : error}`);
    }
    if (time !== null && names.length) this.#ports.waiting.add({ scene, files: names, time });
    this.#set(false);
  }

  #set(isRunning: boolean): void {
    this.isRunning = isRunning;
    this.#ports.changed();
  }
}
