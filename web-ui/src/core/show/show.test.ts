import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Command } from "../../generated/index.ts";
import { testState } from "../../testing/testing.ts";
import { selectScene, setValue } from "../scenes/scenes.ts";
import { Show } from "./show.ts";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

function testShow() {
  const sent: Command[][] = [];
  const frames: (() => void)[] = [];
  const show = new Show(testState(), { deliver: (commands) => sent.push(commands), nextFrame: (run) => frames.push(run) });
  return { show, sent, frame: () => frames.splice(0).forEach((run) => run()) };
}

test("a view hears of the parts it shows, and of no other", () => {
  const { show } = testShow();
  const live = vi.fn();
  const log = vi.fn();
  show.onDidChange(["live"], live);
  show.onDidChange(["log"], log);
  show.receive({ log: ["a line"] });
  expect(log).toHaveBeenCalledTimes(1);
  expect(live).not.toHaveBeenCalled();
});

test("controls come only for the scenes that changed: the others keep theirs", () => {
  const { show } = testShow();
  show.receive({ controls: { "g/s1": { values: { speed: 1 } }, "g/s2": { values: { speed: 2 } } } });
  show.receive({ controls: { "g/s2": { values: { speed: 3 } } } });
  expect(show.state.controls).toEqual({ "g/s1": { values: { speed: 1 } }, "g/s2": { values: { speed: 3 } } });
});

test("a scene that is gone takes its controls with it", () => {
  const { show } = testShow();
  show.receive({ controls: { "g/s1": { values: { speed: 1 } } } });
  show.receive({ show: { ...show.state.show, scenes: show.state.show.scenes.slice(2) } });
  expect(show.state.controls).toEqual({});
});

test("a change is seen at once, over what the show still sends, until the show has it", () => {
  const { show, sent } = testShow();
  const old = show.state.show;
  selectScene(show, "g/s3");
  expect(show.state.show.selected).toBe("g/s3");
  expect(sent).toEqual([[{ do: "select", scene: "g/s3" }]]);
  show.receive({ show: { ...old } });
  expect(show.state.show.selected).toBe("g/s3");
  show.receive({ show: { ...old, selected: "g/s3" } });
  show.receive({ show: { ...old, selected: "g/s5" } });
  expect(show.state.show.selected).toBe("g/s5");
});

test("a change the show does not take ends after a while, and the views hear of it", () => {
  const { show } = testShow();
  selectScene(show, "g/s3");
  const drawn = vi.fn();
  show.onDidChange(["show"], drawn);
  vi.advanceTimersByTime(3100);
  expect(show.state.show.selected).toBe(null);
  expect(drawn).toHaveBeenCalled();
});

test("there and back within a moment: the show passing through the first does not throw the page back", () => {
  const { show } = testShow();
  const old = show.state.show;
  selectScene(show, "g/s1");
  selectScene(show, null);
  show.receive({ show: { ...old } });
  show.receive({ show: { ...old, selected: "g/s1" } });
  expect(show.state.show.selected).toBe(null);
});

test("a value dragged goes out once a frame, the last one", () => {
  const { show, sent, frame } = testShow();
  setValue(show, "g/s1", "speed", 1);
  setValue(show, "g/s1", "speed", 2);
  expect(sent).toEqual([]);
  frame();
  expect(sent).toEqual([[{ scene: "g/s1", do: "setValue", name: "speed", value: 2 }]]);
});
