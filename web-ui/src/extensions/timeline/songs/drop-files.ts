import type { UploadSong } from "./upload-song.ts";

const SOUND = /\.(wav|aiff?|mp3|flac|m4a|aac|ogg)$/i;

interface DropPorts {
  readonly upload: UploadSong;
  /** The second of the timeline under the pointer, if that is on the songs' track. */
  timeAt(event: MouseEvent): number | null;
  /** Whether a timeline is open, whose folder takes the files. */
  isOpen(): boolean;
  say(message: string): void;
}

/** Sound files dragged from the computer onto `element` go into the open timeline's folder; on the songs' track they become songs there. */
export function takeDroppedFiles(element: HTMLElement, { upload, timeAt, isOpen, say }: DropPorts): void {
  const hasFiles = ({ dataTransfer }: DragEvent) => !!dataTransfer?.types.includes("Files");
  const light = (on: boolean) => element.classList.toggle("timelines--takes-files", on);
  element.addEventListener("dragover", (event) => {
    if (!hasFiles(event)) return;
    // (without this the browser opens the file instead of the page)
    event.preventDefault();
    light(isOpen());
  });
  element.addEventListener("dragleave", ({ relatedTarget }) => {
    if (!element.contains(relatedTarget as Node | null)) light(false);
  });
  element.addEventListener("drop", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    light(false);
    if (!isOpen()) return say("open a timeline first: the files go into its folder");
    const files = [...event.dataTransfer!.files];
    const sounds = files.filter(({ name }) => SOUND.test(name));
    if (sounds.length < files.length) say(`not a sound file: ${files.filter((file) => !sounds.includes(file)).map(({ name }) => name).join(", ")}`);
    void upload.bringIn(sounds, timeAt(event));
  });
}
