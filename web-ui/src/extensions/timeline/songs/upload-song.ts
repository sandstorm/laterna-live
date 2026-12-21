import type { UploadReply } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";

/** Brings a sound file into the open timeline's folder. */
export class UploadSong {
  readonly #editor: Editor;
  readonly #say: (message: string) => void;
  readonly #changed: () => void;
  isRunning = false;

  constructor(editor: Editor, { say, changed }: { say(message: string): void; changed(): void }) {
    this.#editor = editor;
    this.#say = say;
    this.#changed = changed;
  }

  button(): HTMLElement {
    const picked = (event: Event) => {
      const input = event.target as HTMLInputElement;
      const [...files] = input.files ?? [];
      input.value = "";
      void this.#all(files);
    };
    return html`<label class="song-tile song-tile--upload">${this.isRunning ? "uploading…" : "＋ sound file"}
      <input type="file" accept="audio/*,.wav,.aif,.aiff,.mp3,.flac,.m4a,.aac,.ogg" multiple disabled=${this.isRunning} onchange=${picked} hidden>
    </label>`;
  }

  async #all(files: File[]): Promise<void> {
    const { scene } = this.#editor.view.now;
    if (!scene || !files.length) return;
    this.#set(true);
    try {
      for (const file of files) await upload(scene, file);
    } catch (error) {
      this.#say(`upload: ${error instanceof Error ? error.message : error}`);
    }
    this.#set(false);
  }

  #set(isRunning: boolean): void {
    this.isRunning = isRunning;
    this.#changed();
  }
}

async function upload(scene: string, file: File): Promise<void> {
  const response = await fetch(`/api/song?scene=${encodeURIComponent(scene)}&name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  const reply = (await response.json()) as UploadReply;
  if (!reply.ok) throw new Error(reply.error ?? "the show did not take it");
}
