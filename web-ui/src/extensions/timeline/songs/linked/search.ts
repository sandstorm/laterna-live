import type { SongFolder } from "../../../../generated/index.ts";

/** The most files that are drawn: more are found by typing. */
const MOST = 200;

/** Folders with the files in them that are shown; `more`: as many were found besides. */
export interface Found {
  readonly shown: readonly { readonly folder: SongFolder; readonly files: readonly string[] }[];
  readonly more: number;
}

/** The files that have every word of `typed` in their path, in any order. Nothing typed: all. */
export function found(folders: readonly SongFolder[], typed: string): Found {
  const words = plain(typed).split(/\s+/).filter(Boolean);
  const all = folders.map((folder) => ({ folder, files: (folder.files ?? []).filter((file) => words.every((word) => plain(file).includes(word))) }));
  let room = MOST;
  const shown = all.map(({ folder, files }) => {
    const some = files.slice(0, room);
    room -= some.length;
    return { folder, files: some };
  });
  const count = all.reduce((sum, { files }) => sum + files.length, 0);
  return { shown, more: Math.max(0, count - MOST) };
}

/** Without accents and capitals (a Mac's file names have the accents as signs of their own). */
function plain(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}
