import { expect, test } from "vitest";
import { followZoomGestures } from "./zoom-gestures.ts";

function testBox() {
  const box = document.createElement("div");
  box.innerHTML = '<div class="ruler"></div><div class="lane"></div>';
  document.body.replaceChildren(box);
  let scale = 20;
  followZoomGestures(box, ".ruler", { scale: () => scale, zoomTo: (to) => (scale = to) });
  return { box, lane: box.querySelector(".lane")!, ruler: box.querySelector(".ruler")!, scale: () => Math.round(scale) };
}

/** Fingers at these places (px from the left), all on `target`. */
function touch(type: string, target: Element, ...places: number[]): void {
  const touches = places.map((clientX) => ({ clientX, clientY: 0, target }));
  target.dispatchEvent(Object.assign(new Event(type, { bubbles: true, cancelable: true }), { touches }));
}

test("two fingers go on zooming when what they are on was drawn anew", () => {
  const { box, lane, scale } = testBox();
  touch("touchstart", lane, 100, 200);
  touch("touchmove", lane, 50, 250);
  expect(scale()).toBe(40);
  lane.remove();
  touch("touchmove", lane, 0, 300);
  expect(scale()).toBe(60);
  touch("touchend", lane, 0);
  touch("touchmove", lane, 0, 100);
  expect([scale(), box.style.overflowX]).toEqual([60, ""]);
});

test("the wheel zooms with Ctrl, and over the ruler up and down", () => {
  const { lane, ruler, scale } = testBox();
  const wheel = (target: Element, how: WheelEventInit) => target.dispatchEvent(new WheelEvent("wheel", { bubbles: true, cancelable: true, ...how }));
  wheel(lane, { deltaY: -100 });
  wheel(ruler, { deltaX: -100, deltaY: -10 });
  expect(scale()).toBe(20);
  wheel(lane, { deltaY: -100, ctrlKey: true });
  expect(scale()).toBe(54);
  wheel(ruler, { deltaY: 100 });
  expect(scale()).toBe(20);
});
