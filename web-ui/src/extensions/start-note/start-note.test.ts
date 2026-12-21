import { beforeEach, expect, test } from "vitest";
import { Show } from "../../core/show/show.ts";
import type { ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { testState } from "../../testing/testing.ts";
import { startNote } from "./start-note.ts";

function said(note: string | null): string[] {
  const state = testState();
  state.show.startNote = note;
  const show = new Show(state, { deliver: () => {}, nextFrame: (run) => run() });
  const messages: string[] = [];
  const window = { showMessage: (text: string) => messages.push(text) };
  startNote.activate({ show, window, subscriptions: [] } as unknown as ExtensionContext);
  return messages;
}

beforeEach(() => localStorage.clear());

test("a restart after a crash is said once on this device", () => {
  expect(said("Restarted after a crash at 21:14.")).toEqual(["Restarted after a crash at 21:14."]);
  expect(said("Restarted after a crash at 21:14.")).toEqual([]);
  expect(said("Restarted after a crash at 21:20.")).toEqual(["Restarted after a crash at 21:20."]);
});

test("a start with nothing to say says nothing", () => {
  expect(said(null)).toEqual([]);
});
