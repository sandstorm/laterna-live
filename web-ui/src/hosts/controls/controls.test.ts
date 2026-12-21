import { expect, test, vi } from "vitest";
import type { Param, ParamValue } from "../../generated/index.ts";
import { testScene } from "../../testing/testing.ts";
import { Controls, type ControlTarget } from "./controls.ts";

const mirror: Param = { name: "mirror", label: "mirror", kind: "bool", default: false };
const title: Param = { name: "title", label: "title", kind: "text", default: "" };

function testTarget(value: ParamValue, more: Omit<Partial<ControlTarget>, "valueOf"> = {}) {
  const set = vi.fn();
  const target: ControlTarget = { scene: testScene("g/s1"), size: [16, 9], valueOf: () => value, set, isMoved: () => false, ...more };
  return { target, values: () => set.mock.calls.map(([, sent]) => sent) };
}

test("a switch tapped twice goes there and back, also before the show has the first tap", () => {
  const { target, values } = testTarget(false);
  const control = new Controls().create(mirror, target)!;
  control.sync();
  const button = control.element.querySelector("button")!;
  button.click();
  button.click();
  expect(values()).toEqual([true, false]);
});

test("a value that something else moves is not set", () => {
  const { target, values } = testTarget(false, { isMoved: () => true });
  const control = new Controls().create(mirror, target)!;
  control.sync();
  control.element.querySelector("button")!.click();
  expect(values()).toEqual([]);
  expect(control.element.textContent).toContain("off");
});

test("text goes out with each key, or with Enter only", () => {
  for (const [waits, sent] of [[false, ["Mia"]], [true, []]] as const) {
    const { target, values } = testTarget("", { waitsForEnter: () => waits });
    const input = new Controls().create(title, target)!.element.querySelector("input")!;
    input.value = "Mia";
    input.dispatchEvent(new Event("input"));
    expect(values()).toEqual(sent);
    input.dispatchEvent(new Event("change"));
    expect(values().at(-1)).toBe("Mia");
  }
});

test("text being typed is not overwritten", () => {
  const { target } = testTarget("the show's");
  const control = new Controls().create(title, target)!;
  document.body.append(control.element);
  const input = control.element.querySelector("input")!;
  input.focus();
  input.value = "half ty";
  control.sync();
  expect(input.value).toBe("half ty");
  input.blur();
  control.sync();
  expect(input.value).toBe("the show's");
});
