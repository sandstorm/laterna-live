import { expect, test, vi } from "vitest";
import { Gesture } from "./gesture.ts";

test("a gesture ends once, also when the window loses the focus first", () => {
  const end = vi.fn();
  const gesture = new Gesture(end);
  gesture.ended();
  expect(end).not.toHaveBeenCalled();
  gesture.began();
  gesture.began();
  window.dispatchEvent(new Event("blur"));
  gesture.ended();
  expect(end).toHaveBeenCalledOnce();
  window.dispatchEvent(new Event("blur"));
  expect(end).toHaveBeenCalledOnce();
});

test("a hidden page ends it", () => {
  const end = vi.fn();
  new Gesture(end).began();
  document.dispatchEvent(new Event("visibilitychange"));
  expect(end).toHaveBeenCalledOnce();
});
