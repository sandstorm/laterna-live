import { expect, test } from "vitest";
import type { SpeedEditorInput, SpeedEditorKey } from "../../../generated/index.ts";
import { tested, testText } from "./wheel-test.ts";

const input = (held: SpeedEditorKey[], jog: number, sum: number, count: number): SpeedEditorInput => ({
  device: "Speed Editor",
  link: "usb",
  battery: null,
  held,
  presses: {},
  jog,
  shuttle: 0,
  reports: { sum, count },
});

test("a key down begins it, the wheel's reports count while it is held, the key up keeps what it measured", () => {
  expect(testText(tested(null, input([], 50, 900, 3), 0))).toBe("Hold a key, turn the wheel once.");
  let test = tested(null, input(["cut"], 50, 900, 3), 1000);
  test = tested(test, input(["cut"], 230, 60_900, 40), 1800);
  test = tested(test, input(["cut"], 410, 120_900, 80), 3000);
  expect(testText(test)).toBe("360° counted · reports: 77, sum 120000 · 2.0 s …");
  test = tested(test, input([], 410, 120_900, 80), 5000);
  expect(testText(test), "the time up to the last report").toBe("360° counted · reports: 77, sum 120000 · 2.0 s");
  expect(tested(test, input([], 500, 200_000, 90), 6000), "nothing held: it stays").toBe(test);
  expect(testText(tested(test, input(["in"], 500, 200_000, 90), 7000)), "the next key begins anew").toBe("0° counted · reports: 0, sum 0 · 0.0 s …");
});
