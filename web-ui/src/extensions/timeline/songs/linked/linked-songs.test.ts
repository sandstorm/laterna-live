import { afterEach, expect, test, vi } from "vitest";
import type { Command, SongFile, SongFolder } from "../../../../generated/index.ts";
import { EventEmitter } from "../../../../core/event-emitter/event-emitter.ts";
import type { AppWindow } from "../../../../hosts/window/window.ts";
import type { Editor } from "../../editor/editor.ts";
import type { WaitingSongs } from "../waiting-songs.ts";
import { LinkedSongs } from "./linked-songs.ts";

const FOLDERS: SongFolder[] = [{ name: "set", path: "/music/set", files: ["a.mp3", "late/b.mp3"], used: ["Evening"] }, { name: "gone", path: "/usb/gone", files: null, used: [] }];

afterEach(() => document.body.replaceChildren());

/** The list, opened to put a song at `time`. */
async function open(time: number | null) {
  HTMLDialogElement.prototype.showModal ??= () => {};
  HTMLDialogElement.prototype.close ??= () => {};
  const sent: Command[] = [];
  const said: string[] = [];
  const add = vi.fn();
  const element = document.createElement("div");
  const closed = new EventEmitter<void>();
  const window = {
    openFlyout: (_: HTMLElement, content: Node) => {
      element.append(content);
      document.body.append(element);
      return { element, onDidClose: closed.event, place: () => {}, close: () => {} };
    },
    closeFlyout: () => closed.fire(),
    showMessage: (message: string) => said.push(message),
  } as unknown as AppWindow;
  const editor = { view: { now: { scene: "g/show" } }, songFiles: [] as SongFile[], show: { state: { show: { scenes: [{ id: "g/show", name: "Evening" }] }, timelines: [{ scene: "g/show", onAir: true }], sound: { folders: ["set", "gone"] } }, send: (command: Command) => sent.push(command) } } as unknown as Editor;
  const link = vi.fn(async () => ({ ok: false, error: "there is no folder with sound files" }));
  const linked = new LinkedSongs({ editor, window, waiting: { add, placeReady: () => {} } as unknown as WaitingSongs, server: { folders: async () => FOLDERS, link } });
  linked.open({ anchor: document.createElement("button"), time });
  await vi.waitFor(() => expect(element.querySelector(".linked-songs__row")).not.toBeNull());
  const press = (selector: string) => element.querySelector<HTMLElement>(selector)!.click();
  return { element, press, sent, said, add, link };
}

test("a chosen file is read, and becomes a song where + was tapped", async () => {
  const { press, sent, add } = await open(12);
  press(".linked-songs__row:nth-child(3)");
  expect(sent).toEqual([{ timeline: "g/show", do: "addSongFile", file: "set/late/b.mp3" }]);
  expect(add).toHaveBeenCalledWith({ scene: "g/show", files: ["set/late/b.mp3"], time: 12 });
});

test("from the library it only goes into the library", async () => {
  const { press, sent, add } = await open(null);
  press(".linked-songs__row");
  expect(sent).toHaveLength(1);
  expect(add).not.toHaveBeenCalled();
});

test("a folder that is gone is said to be; one with songs in use is unlinked only after a question", async () => {
  const { element, press, sent } = await open(null);
  expect(element.querySelector(".linked-songs__head--missing")!.textContent).toContain("not found: /usb/gone");
  press('[aria-label="unlink gone"]');
  expect(sent).toEqual([{ do: "unlinkSongFolder", name: "gone" }]);
  press('[aria-label="unlink set"]');
  await Promise.resolve();
  expect(sent).toHaveLength(1);
  expect(element.querySelector(".dialog__effect")!.textContent).toContain("Evening");
  expect(element.querySelector(".dialog__on-air")!.textContent).toContain("Evening");
  press(".dialog__button--go");
  await vi.waitFor(() => expect(sent.at(-1)).toEqual({ do: "unlinkSongFolder", name: "set" }));
});

test("a folder that cannot be linked is said, what was typed stays", async () => {
  const { element, press, said, link } = await open(null);
  const field = element.querySelector<HTMLInputElement>(".linked-songs__link input")!;
  field.value = "~/nothing";
  press(".linked-songs__link button");
  await vi.waitFor(() => expect(said).toEqual(["linked folders: there is no folder with sound files"]));
  expect([link.mock.calls, field.value]).toEqual([[["~/nothing"]], "~/nothing"]);
});
