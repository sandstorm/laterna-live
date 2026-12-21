import { beforeEach, expect, test, vi } from "vitest";
import type { SongFile, Timeline } from "../../../generated/index.ts";
import { Show } from "../../../core/show/show.ts";
import { testState } from "../../../testing/testing.ts";
import { Editor } from "../editor/editor.ts";
import { takeDroppedFiles } from "./drop-files.ts";
import { UploadSong } from "./upload-song.ts";
import { WaitingSongs } from "./waiting-songs.ts";

const SCENE = "g/show";

beforeEach(() => vi.useFakeTimers());

/** An open, empty timeline; `files`: what the show says of the sound files beside it. */
async function open() {
  const timeline: Timeline = { version: 1, songs: [], presets: {}, tracks: [] };
  const state = { scene: SCENE, revision: 1, refused: 0, playing: false, fadingOut: false, position: 0, onAir: false, locked: false, error: null, hasSongs: false };
  const start = testState();
  const show = new Show({ ...start, timelines: [state] }, { deliver: () => {}, nextFrame: () => {} });
  const said: string[] = [];
  const editor = new Editor(show, { fetchContent: async () => ({ scene: SCENE, revision: 1, timeline }), fetchPeaks: async () => new Uint8Array(), nextFrame: () => {}, say: (message) => said.push(message), ask: async () => true });
  editor.view.change({ scene: SCENE });
  editor.session.follow(SCENE);
  await vi.advanceTimersByTimeAsync(0);
  const waiting = new WaitingSongs(editor, (message) => said.push(message));
  const upload = new UploadSong(editor, { say: (message) => said.push(message), changed: () => {}, waiting, send: async (_, file) => file.name });
  const files = (...songs: SongFile[]) => {
    show.receive({ sound: { ...show.state.sound, songs: { [SCENE]: songs } } });
    waiting.placeReady();
  };
  const songs = () => editor.session.timeline!.songs.map(({ file, start: at, length }) => [file, at, length]);
  return { editor, upload, waiting, files, songs, said };
}

const read = (file: string, seconds: number): SongFile => ({ file, seconds, looking: false, beat: null, error: null }) as SongFile;
const file = (name: string) => new File([], name);

test("files picked for a place become songs there, one after the other, once they are read", async () => {
  const { upload, waiting, files, songs } = await open();
  await upload.bringIn([file("a.mp3"), file("b.mp3")], 10);
  expect(waiting.here).toHaveLength(1);
  files({ ...read("a.mp3", 60), looking: true });
  expect(songs()).toEqual([]);
  files(read("a.mp3", 60));
  expect(songs()).toEqual([["a.mp3", 10, 60]]);
  files(read("a.mp3", 60), read("b.mp3", 30));
  expect(songs()).toEqual([["a.mp3", 10, 60], ["b.mp3", 70, 30]]);
  expect(waiting.here).toEqual([]);
});

test("one that cannot be read is said, the next one takes its place", async () => {
  const { upload, files, songs, said } = await open();
  await upload.bringIn([file("a.mp3"), file("b.mp3")], 10);
  files({ ...read("a.mp3", 0), seconds: null, error: "no sound" }, read("b.mp3", 30));
  files(read("b.mp3", 30));
  expect([songs(), said]).toEqual([[["b.mp3", 10, 30]], ["a.mp3: no sound"]]);
});

test("given up, and said, when the timeline goes on air meanwhile or the show does not take a file", async () => {
  const { editor, upload, waiting, files, songs, said } = await open();
  await upload.bringIn([file("a.mp3")], 10);
  vi.advanceTimersByTime(20_000);
  files();
  expect(waiting.here).toHaveLength(1);
  vi.advanceTimersByTime(20_000);
  files();
  expect([waiting.here, said]).toEqual([[], ["not placed: a.mp3: the show did not take it"]]);
  await upload.bringIn([file("b.mp3")], 10);
  const { show } = editor;
  show.receive({ timelines: [{ ...show.state.timelines[0], onAir: true, locked: true }] });
  files(read("b.mp3", 30));
  expect([waiting.here, songs(), said.at(-1)]).toEqual([[], [], "not placed: b.mp3: the timeline is on air"]);
});

test("dropped files go into the folder, on the songs' track into the timeline too", async () => {
  const { upload, said } = await open();
  const bringIn = vi.spyOn(upload, "bringIn");
  const element = document.createElement("div");
  let time: number | null = null;
  takeDroppedFiles(element, { upload, timeAt: () => time, isOpen: () => true, say: (message) => said.push(message) });
  const drop = (...files: File[]) => element.dispatchEvent(Object.assign(new Event("drop", { cancelable: true }), { dataTransfer: { types: ["Files"], files } }));
  const [song, text] = [file("a.WAV"), file("notes.txt")];
  drop(song, text);
  expect(bringIn).toHaveBeenLastCalledWith([song], null);
  expect(said).toEqual(["not a sound file: notes.txt"]);
  time = 12;
  drop(song);
  expect(bringIn).toHaveBeenLastCalledWith([song], 12);
});
