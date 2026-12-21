const SOUND = /\.(wav|aiff?|mp3|flac|m4a|aac|ogg)$/i;

/** Whether a file of this name can be a song. */
export function isSoundFile(name: string): boolean {
  return SOUND.test(name);
}

/** A sound file's name without its folders and its ending. */
export function fileName(file: string): string {
  return file.replace(/^.*\//, "").replace(/\.[^.]+$/, "");
}
