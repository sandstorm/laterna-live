import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Command, MusicPart, MusicSong } from "../../generated/index.ts";
import { Peaks } from "../../core/peaks/peaks.ts";
import { Show } from "../../core/show/show.ts";
import { testState } from "../../testing/testing.ts";
import { AddSongs } from "./add-songs.ts";
import { MusicButton } from "./music-button.ts";
import { MusicPanel } from "./music-panel.ts";

const songs: MusicSong[] = ["a", "b", "c"].map((name, k) => ({ id: k + 1, file: `set/${name}.mp3`, error: null, seconds: 100, gain: 2 }));

beforeEach(() => {
  // (jsdom has no layout: each song is 10 px high)
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const k = this.classList.contains("playlist__song") ? [...this.parentElement!.children].indexOf(this) : 0;
    return { left: 0, width: 200, top: k * 10, bottom: this.classList.contains("playlist__song") ? k * 10 + 10 : 1000 } as DOMRect;
  });
});

afterEach(() => {
  vi.restoreAllMocks();
  document.body.replaceChildren();
});

/** The panel of a show whose player is as in `music`. */
function open(music: Partial<MusicPart>) {
  const sent: Command[] = [];
  const said: string[] = [];
  const start = testState();
  const show = new Show({ ...start, music: { ...start.music, songs, current: 1, next: 2, ...music } }, { deliver: (commands) => sent.push(...commands), nextFrame: (run) => run() });
  const send = (command: Command) => show.send(command);
  const say = (message: string) => said.push(message);
  const adding = new AddSongs({ show, server: { folders: async () => [], link: vi.fn() }, say, send: async (_, file) => file.name.toLowerCase() });
  const panel = new MusicPanel({ show, send, adding, peaks: new Peaks(async () => new Uint8Array([1, 2])) });
  document.body.append(panel.element);
  panel.draw();
  const receive = (more: Partial<MusicPart>) => {
    show.receive({ music: { ...show.state.music, ...more } });
    panel.draw();
  };
  const button = (text: string) => [...panel.element.querySelectorAll("button")].find((each) => (each.ariaLabel ?? each.textContent) === text || each.textContent === text)!;
  const names = () => [...panel.element.querySelectorAll(".playlist__name")].map((each) => each.textContent);
  return { panel, sent, said, adding, receive, button, names };
}

test("a tap on a song chooses it; the one that plays is not removed", () => {
  const { sent, button } = open({ state: "playing" });
  button("c").click();
  button("remove a").click();
  button("remove b").click();
  expect(sent).toEqual([{ do: "chooseSong", song: 3 }, { do: "dropSong", song: 2 }]);
  expect(button("a").parentElement!.className).toContain("--playing");
  expect(button("b").parentElement!.className).toContain("--next");
});

test("Play is Pause while music runs", () => {
  const { sent, button, receive } = open({});
  button("Play").click();
  receive({ state: "starting" });
  button("Pause").click();
  expect(sent).toEqual([{ do: "playMusic" }, { do: "pauseMusic" }]);
});

test("a song dragged by its grip stays where it was let go until the show has it there", () => {
  const { panel, sent, names, receive } = open({});
  const pointer = (type: string, y: number) => new MouseEvent(type, { clientY: y, bubbles: true, cancelable: true }) as PointerEvent;
  panel.element.querySelector(".playlist__grip")!.dispatchEvent(pointer("pointerdown", 5));
  dispatchEvent(pointer("pointermove", 25));
  expect(names()).toEqual(["b", "c", "a"]);
  dispatchEvent(pointer("pointermove", 15));
  dispatchEvent(pointer("pointerup", 15));
  expect([names(), sent]).toEqual([["b", "a", "c"], [{ do: "moveSong", song: 1, before: 3 }]]);
  receive({ songs });
  expect(names()).toEqual(["a", "b", "c"]);
});

test("a tap on the waveform goes there", () => {
  const { panel, sent } = open({});
  panel.element.querySelector(".song-wave")!.dispatchEvent(new MouseEvent("click", { clientX: 50 }));
  expect(sent).toEqual([{ do: "seekMusic", at: 25 }]);
});

test("the settings", () => {
  const { sent, button } = open({ outputs: [1] });
  for (const name of ["stop", "match songs", "Right", "Left"]) button(name).click();
  expect(sent).toEqual([{ do: "setAfterSong", after: "stop" }, { do: "matchLoudness", on: false }, { do: "setMusicOutputs", outputs: [1, 2] }, { do: "setMusicOutputs", outputs: [] }]);
});

test("files dropped on it are sent and join the playlist", async () => {
  const { panel, sent, said } = open({});
  const files = [new File([], "D.WAV"), new File([], "notes.txt")];
  panel.element.dispatchEvent(Object.assign(new Event("drop", { cancelable: true }), { dataTransfer: { types: ["Files"], files } }));
  await vi.waitFor(() => expect(sent).toEqual([{ do: "addSongs", files: ["d.wav"] }]));
  expect(said).toEqual(["not a sound file: notes.txt"]);
});

test("a folder that is linked becomes the playlist, and is read again", async () => {
  const start = testState();
  const sent: Command[] = [];
  const show = new Show(start, { deliver: (commands) => sent.push(...commands), nextFrame: (run) => run() });
  const folder = (files: string[]) => ({ name: "set", path: "/music/set", files, used: [] });
  let files = ["a.mp3", "b.mp3"];
  const server = { folders: async () => (show.state.sound.folders.length ? [folder(files)] : []), link: async () => ({ ok: true }) };
  const adding = new AddSongs({ show, server, say: vi.fn() });
  document.body.append(adding.element);
  adding.toggle();
  adding.element.querySelector<HTMLInputElement>("[aria-label='folder to link']")!.value = "~/set";
  [...adding.element.querySelectorAll("button")].find((each) => each.textContent === "link folder")!.click();
  show.receive({ sound: { ...show.state.sound, folders: ["set"] } });
  adding.follow();
  const play = (...names: string[]): Command => ({ do: "playFolder", folder: "set", files: names });
  await vi.waitFor(() => expect(sent).toEqual([play("set/a.mp3", "set/b.mp3")]));
  show.receive({ music: { ...show.state.music, folder: "set", songs: songs.slice(0, 2) } });
  await adding.readFolder();
  expect(sent).toHaveLength(1);
  files = ["a.mp3", "b.mp3", "new.mp3"];
  await adding.readFolder();
  expect(sent[1]).toEqual(play("set/a.mp3", "set/b.mp3", "set/new.mp3"));
});

test("the top bar has the time left", () => {
  const button = new MusicButton(() => {}, () => {});
  const music: MusicPart = { ...testState().music, songs, current: 1, state: "playing" };
  button.draw(music);
  button.showPosition(music, 40);
  expect(button.opener.textContent).toBe("a-1:00");
  button.draw(testState().music);
  expect(button.element.querySelector("button")!.disabled).toBe(true);
});
