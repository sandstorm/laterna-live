/** A sound file's name without its folders and its ending. */
export function fileName(file: string): string {
  return file.replace(/^.*\//, "").replace(/\.[^.]+$/, "");
}
