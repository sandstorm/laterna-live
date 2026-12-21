import { beforeEach, expect, test, vi } from "vitest";
import type { Section } from "../geometry/section.ts";
import { SurfaceView, type Surface } from "./surface-view.ts";

const section: Section = { x: 1000, y: 500, width: 1600, height: 900, angle: 0 };
const surface: Surface = {
  size: { width: 4000, height: 2000 },
  picture: null,
  sections: [{ key: "a", name: "Left", color: "red", section, hasSection: true, display: { width: 1920, height: 1080 } }],
  chosen: "a",
  snaps: false,
};

beforeEach(() => {
  // (jsdom has no layout: the surface is 400 page pixels wide, ten of its own to one)
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(400);
  HTMLElement.prototype.setPointerCapture = vi.fn();
});

function testView() {
  const changes: Section[] = [];
  const onDone = vi.fn();
  const view = new SurfaceView({ onChange: (_, next) => changes.push(next), onDone });
  view.draw(surface);
  const pull = (from: string, to: { clientX: number; clientY: number }) => {
    view.element.querySelector(from)!.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, clientX: 100, clientY: 50 }));
    view.element.dispatchEvent(new MouseEvent("pointermove", { clientX: to.clientX, clientY: to.clientY }));
    view.element.dispatchEvent(new MouseEvent("pointerup"));
    return changes.at(-1);
  };
  return { view, pull, changes, onDone };
}

test("a section is moved, and let go it is one step", () => {
  const { pull, onDone } = testView();
  expect(pull(".section-box", { clientX: 130, clientY: 40 })).toEqual({ ...section, x: 1300, y: 400 });
  expect(onDone).toHaveBeenCalledOnce();
});

test("only the chosen section is moved", () => {
  const { view, pull, changes } = testView();
  view.draw({ ...surface, chosen: "b" });
  pull(".section-box", { clientX: 130, clientY: 40 });
  expect(changes).toEqual([]);
});

test("a tap alone changes nothing", () => {
  const { pull, changes, onDone } = testView();
  pull(".section-box", { clientX: 101, clientY: 50 });
  expect(changes).toEqual([]);
  expect(onDone).not.toHaveBeenCalled();
});

test("the round handle turns it to where the pointer is", () => {
  expect(testView().pull(".section-box__turn", { clientX: 200, clientY: 50 })?.angle).toBe(90);
});

test("a corner makes it larger", () => {
  expect(testView().pull(".section-box__corner--bottom-right", { clientX: 116, clientY: 59 })).toEqual({ ...section, x: 1080, y: 545, width: 1760, height: 990 });
});

test("a second finger neither moves it nor lets it go", () => {
  const { view, changes, onDone } = testView();
  const finger = (type: string, pointerId: number, clientX: number) => Object.assign(new MouseEvent(type, { bubbles: true, clientX, clientY: 50 }), { pointerId });
  view.element.querySelector(".section-box")!.dispatchEvent(finger("pointerdown", 1, 100));
  view.element.dispatchEvent(finger("pointermove", 2, 300));
  view.element.dispatchEvent(finger("pointerup", 2, 300));
  expect(changes).toEqual([]);
  view.element.dispatchEvent(finger("pointermove", 1, 130));
  view.element.dispatchEvent(finger("pointerup", 1, 130));
  expect(changes.at(-1)?.x).toBe(1300);
  expect(onDone).toHaveBeenCalledOnce();
});

test("arrow keys are one step, ended also when the window loses the focus", () => {
  const { view, changes, onDone } = testView();
  const box = view.element.querySelector(".section-box")!;
  box.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true }));
  box.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true }));
  expect(changes).toHaveLength(2);
  window.dispatchEvent(new Event("blur"));
  expect(onDone).toHaveBeenCalledOnce();
  box.dispatchEvent(new KeyboardEvent("keyup", { key: "ArrowLeft", bubbles: true }));
  expect(onDone).toHaveBeenCalledOnce();
});

test("an output that is gone loses its section", () => {
  const { view } = testView();
  view.draw({ ...surface, sections: [] });
  expect(view.element.querySelector(".section-box")).toBeNull();
});
