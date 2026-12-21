import { expect, test } from "vitest";
import type { Animation, Param } from "../../generated/index.ts";
import { AnimationEditor } from "./animation-editor.ts";

const speed: Param = { name: "speed", label: "speed", kind: "float", min: 0, max: 2, default: 1 };

test("an end that was dragged stays with the next choice", () => {
  const changes: (Animation | null)[] = [];
  const { element } = new AnimationEditor({ param: speed, animation: null, value: 0.5, onChange: (animation) => changes.push(animation), onDraw: () => {} });
  const tap = (label: string) => [...element.querySelectorAll("button")].find((button) => button.textContent === label)!.click();
  tap("♩ beat");
  const from = element.querySelector<HTMLInputElement>("input[type=range]")!;
  from.value = "1";
  from.dispatchEvent(new Event("input"));
  tap("triangle");
  expect(changes.at(-1)).toMatchObject({ mode: "beat", curve: "triangle", from: 1, to: 2 });
  tap("≋ audio");
  expect(changes.at(-1)).toMatchObject({ mode: "audio", from: 1, to: 2 });
  tap("fixed");
  expect(changes.at(-1)).toBe(null);
});
