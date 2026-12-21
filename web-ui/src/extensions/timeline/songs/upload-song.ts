import type { UploadReply } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";
import { endOf } from "../model/tracks/room.ts";
import { freshSongId, isReady, newSong, withSong } from "../model/songs/songs.ts";

/** Sends a sound file into the folder of the timeline `scene`; its name there. */
export type SendSong = (scene: string, file: File) => Promise<string>;

/** Sound files that become songs, one after the other from `time` on, each as soon as the show has read it. */
export interface WaitingSongs {
  readonly scene: string;
  readonly files: readonly string[];
  readonly time: number;
}

interface UploadPorts {
  say(message: string): void;
  /** What is shown of it is another now. */
  changed(): void;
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
  #waiting: WaitingSongs[] = [];
  isRunning = false;

  constructor(editor: Editor, ports: UploadPorts) {
    this.#editor = editor;
    this.#ports = ports;
    this.element = html<HTMLInputElement>`<input type="file" accept="audio/*,.wav,.aif,.aiff,.mp3,.flac,.m4a,.aac,.ogg" multiple hidden onchange=${() => this.#picked()}>`;
  }

  /** Those of the open timeline that are not songs yet. */
  get waiting(): readonly WaitingSongs[] {
    return this.#waiting.filter(({ scene }) => scene === this.#editor.view.now.scene);
  }

  button(): HTMLElement {
    return html`<button class="song-tile song-tile--upload" disabled=${this.isRunning} onclick=${() => this.pick(null)}>${this.isRunning ? "uploading…" : "＋ sound file"}</button>`;
  }

  /** Opens the file picker; the files become songs from `time` on (null: they only go into the folder). */
  pick(time: number | null): void {
    this.#time = time;
    this.element.click();
  }

  /** Files the show has read meanwhile become songs. */
  placeReady(): void {
    const { session, view } = this.#editor;
    for (const batch of this.waiting) {
      const [name, ...files] = batch.files;
      const file = this.#editor.songFiles.find((each) => each.file === name);
      if (file?.error) {
        this.#ports.say(`${name}: ${file.error}`);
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

  #replace(batch: WaitingSongs, by: WaitingSongs): void {
    this.#waiting = this.#waiting.map((each) => (each === batch ? by : each)).filter(({ files }) => files.length);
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
    if (time !== null && names.length) this.#waiting.push({ scene, files: names, time });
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
