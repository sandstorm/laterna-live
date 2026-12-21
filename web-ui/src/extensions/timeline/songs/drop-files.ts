import { onSoundFilesDropped } from "../../../hosts/sound-files/sound-files.ts";
import type { UploadSong } from "./upload-song.ts";

interface DropPorts {
  readonly upload: UploadSong;
  /** Where in the timeline they become songs (null: they only go into the folder). */
  timeAt(event: MouseEvent): number | null;
  /** Whether a timeline is open, whose folder takes the files. */
  isOpen(): boolean;
  say(message: string): void;
}

/** Sound files dragged from the computer onto `element` go into the open timeline's folder and become songs. */
export function takeDroppedFiles(element: HTMLElement, { upload, timeAt, isOpen, say }: DropPorts): void {
  onSoundFilesDropped(element, {
    light: (on) => element.classList.toggle("timelines--takes-files", on && isOpen()),
    take: (sounds, event) => {
      if (!isOpen()) return say("open a timeline first: the files go into its folder");
      void upload.bringIn(sounds, timeAt(event));
    },
    say,
  });
}
