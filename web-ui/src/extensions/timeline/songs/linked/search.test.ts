import { expect, test } from "vitest";
import type { SongFolder } from "../../../../generated/index.ts";
import { found } from "./search.ts";

const folder = (name: string, files: string[] | null): SongFolder => ({ name, path: `/music/${name}`, files, used: [] });
const names = (folders: SongFolder[], typed: string) => found(folders, typed).shown.map(({ files }) => files);

test("every word is somewhere in the path, without accents and capitals", () => {
  const folders = [folder("set", ["Late/Cafe\u0301 Noir.mp3", "Early/noir.wav"]), folder("gone", null)];
  expect(names(folders, " ")).toEqual([["Late/Cafe\u0301 Noir.mp3", "Early/noir.wav"], []]);
  expect(names(folders, "noir CAFÉ")).toEqual([["Late/Cafe\u0301 Noir.mp3"], []]);
  expect(names(folders, "early")).toEqual([["Early/noir.wav"], []]);
});

test("of thousands only the first are drawn", () => {
  const many = Array.from({ length: 150 }, (_, k) => `${k}.mp3`);
  const { shown, more } = found([folder("a", many), folder("b", many)], "");
  expect([shown.map(({ files }) => files.length), more]).toEqual([[150, 50], 100]);
});
