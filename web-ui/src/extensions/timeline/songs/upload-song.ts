import type { UploadReply } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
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
    this.element = html<HTMLInputElement>`<input type="file" accept="audio/*,.wav,.aif,.aiff,.mp3,.flac,.m4a,.aac,.ogg" multiple hidden onchange=${() => this.#picked()}>`;
  }

  button(): HTMLElement {
    return html`<button class="song-tile song-tile--upload" disabled=${this.isRunning} onclick=${() => this.pick(null)}>${this.isRunning ? "uploading…" : "＋ sound file"}</button>`;
  }

  /** Opens the file picker; the files become songs from `time` on (null: they only go into the folder). */
  pick(time: number | null): void {
    this.#time = time;
    this.element.click();
  }

  #picked(): void {
    const files = [...(this.element.files ?? [])];
    this.element.value = "";
    void this.bringIn(files, this.#time);
  }

  /** `files` into the open timeline's folder, and from `time` on into the timeline. */
  async bringIn(files: readonly File[], time: number | null): Promise<void> {
    const { scene } = this.#editor.view.now;
    if (!scene || !files.length) return;
    this.#set(true);
    const names: string[] = [];
    try {
      for (const file of files) names.push(await (this.#ports.send ?? upload)(scene, file));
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

async function upload(scene: string, file: File): Promise<string> {
  const response = await fetch(`/api/song?scene=${encodeURIComponent(scene)}&name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  const reply = (await response.json()) as UploadReply;
  if (!reply.ok || !reply.value) throw new Error(reply.error ?? "the show did not take it");
  return reply.value;
}
