import { expect, test } from "vitest";
import type { SoundOutputs, SoundView } from "../../../generated/index.ts";
import { channelChoices, deviceChoices, withNewOutput, withoutOutput, withOutput } from "./outputs.ts";

const PA = { id: 4, name: "PA L", device: "Fireface", channel: 3, level: -3 };
const SETTINGS: SoundOutputs = { outputs: [PA], delay: 40 };
const NOW: SoundView = { devices: [{ name: "Fireface", channels: 4 }], open: null, warnings: [] };

test("a new output comes after the last one, on its device", () => {
  const { outputs, delay } = withNewOutput(SETTINGS);
  expect([outputs[1], delay]).toEqual([{ id: 5, name: "Output 5", device: "Fireface", channel: 4, level: 0 }, 40]);
  expect(withNewOutput({ outputs: [], delay: 0 }).outputs[0]).toMatchObject({ id: 1, device: "", channel: 1 });
});

test("one output changes or goes, the others stay", () => {
  const two = withNewOutput(SETTINGS);
  expect(withOutput(two, 4, { level: 0 }).outputs).toEqual([{ ...PA, level: 0 }, two.outputs[1]]);
  expect(withoutOutput(two, 4).outputs).toEqual([two.outputs[1]]);
});

test("what is set can be chosen though the device is not there or has fewer channels", () => {
  expect(deviceChoices(NOW, "Fireface").map(({ value }) => value)).toEqual(["", "Fireface"]);
  expect(deviceChoices(NOW, "Gone").at(-1)).toEqual({ value: "Gone", label: "Gone (not there)" });
  expect(channelChoices(NOW, PA)).toEqual([1, 2, 3, 4]);
  expect(channelChoices(NOW, { ...PA, channel: 7 })).toEqual([1, 2, 3, 4, 7]);
});
