import type { UploadReply } from "../../generated/index.ts";
import { isSoundFile } from "../../core/sound-files/sound-files.ts";
import { html } from "../dom/dom.ts";

/** A file picker for sound files; it has to be in the page, and opens with `click()`. */
export function soundFilePicker(picked: (files: File[]) => void): HTMLInputElement {
  const changed = () => {
    const files = [...(picker.files ?? [])];
    picker.value = "";
    picked(files);
  };
  const picker = html<HTMLInputElement>`<input type="file" accept="audio/*,.wav,.aif,.aiff,.mp3,.flac,.m4a,.aac,.ogg" multiple hidden onchange=${changed}>`;
  return picker;
}

/** Sends a sound file into the folder of the timeline `scene` (null: of the music player); its name there. */
export async function sendSoundFile(scene: string | null, file: File): Promise<string> {
  const response = await fetch(`/api/song?${of(scene)}name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  const reply = (await response.json()) as UploadReply;
  if (!reply.ok || !reply.value) throw new Error(reply.error ?? "the show did not take it");
  return reply.value;
}

/** The waveform of a sound file of the timeline `scene` (null: of the music player): a byte for each 1/50 s. */
export async function fetchPeaks(scene: string | null, file: string): Promise<Uint8Array> {
  const response = await fetch(`/api/song/peaks?${of(scene)}file=${encodeURIComponent(file)}`);
  if (!response.ok) throw new Error(`${file}: no waveform`);
  return new Uint8Array(await response.arrayBuffer());
}

function of(scene: string | null): string {
  return scene === null ? "" : `scene=${encodeURIComponent(scene)}&`;
}

interface DropPorts {
  /** Files are over it, or not any more. */
  light(on: boolean): void;
  take(sounds: File[], event: DragEvent): void;
  say(message: string): void;
}

/** Files dragged from the computer onto `element`: its sound files are taken. */
export function onSoundFilesDropped(element: HTMLElement, { light, take, say }: DropPorts): void {
  const hasFiles = ({ dataTransfer }: DragEvent) => !!dataTransfer?.types.includes("Files");
  element.addEventListener("dragover", (event) => {
    if (!hasFiles(event)) return;
    // (without this the browser opens the file instead of the page)
    event.preventDefault();
    light(true);
  });
  element.addEventListener("dragleave", ({ relatedTarget }) => {
    if (!element.contains(relatedTarget as Node | null)) light(false);
  });
  element.addEventListener("drop", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    light(false);
    const files = [...event.dataTransfer!.files];
    const others = files.filter(({ name }) => !isSoundFile(name));
    if (others.length) say(`not a sound file: ${others.map(({ name }) => name).join(", ")}`);
    take(files.filter(({ name }) => isSoundFile(name)), event);
  });
}
