import { expect, test } from "vitest";
import { APC_MAP, exampleLight, MODE_BUTTONS, padPart, SIDE_BUTTONS } from "./apc-map.ts";
import { EXAMPLE_LIT, entriesFor, keyFunction, labelLines, SPEED_EDITOR_KEYS, SPEED_EDITOR_MAP } from "./speed-editor-map.ts";

const apcParts = new Set(APC_MAP.map(({ id }) => id));

test("every part of the APC is explained, and every explanation has a part", () => {
  const drawn = new Set<string>();
  for (let row = 0; row < 8; row++) for (let col = 0; col < 8; col++) drawn.add(padPart(row, col));
  for (const { part } of [...SIDE_BUTTONS, ...MODE_BUTTONS]) drawn.add(part);
  for (const part of ["shift", "faders", "t-bar"]) drawn.add(part);
  expect([...drawn].sort()).toEqual([...apcParts].sort());
});

test("the APC's grid as grid.rs has it", () => {
  expect(padPart(0, 3)).toBe("bank");
  expect(padPart(4, 0)).toBe("pgm");
  expect(padPart(5, 7)).toBe("pvw");
  expect(padPart(7, 6)).toBe("presets");
  expect(padPart(6, 7)).toBe("random");
  expect(padPart(7, 7)).toBe("reset");
  expect(SIDE_BUTTONS.map(({ label }) => label)).toEqual(["ME 1", "ME 2", "DSK 1 AUTO", "DSK 2 AUTO", "", "TAP", "CUT", "AUTO"]);
});

test("the example lights as leds.rs: the bank shown bright, others dim; grey never dim", () => {
  expect(exampleLight(0, 0)).toEqual({ colour: "red", dim: false });
  expect(exampleLight(0, 1)).toEqual({ colour: "white", dim: true });
  expect(exampleLight(0, 7)).toBeNull();
  expect(exampleLight(1, 0)).toEqual({ colour: "grey", dim: false });
  expect(exampleLight(6, 7)).toEqual({ colour: "purple", dim: false });
});

test("every key the map names is on the device, once", () => {
  const onDevice = SPEED_EDITOR_KEYS.map(({ key }) => key);
  expect(new Set(onDevice).size).toBe(onDevice.length);
  const named = SPEED_EDITOR_MAP.flatMap(({ keys }) => keys);
  expect(new Set(named).size).toBe(named.length);
  for (const key of named) expect(onDevice).toContain(key);
  for (const key of Object.values(EXAMPLE_LIT).flat()) expect(onDevice).toContain(key);
});

test("the Speed Editor has its 43 keys and the wheel", () => {
  expect(SPEED_EDITOR_KEYS.length).toBe(44);
  expect(SPEED_EDITOR_KEYS.filter(({ led }) => led).length).toBe(21);
});

test("a key does what its mode says; keys the map leaves out do nothing", () => {
  expect(keyFunction("CAM3", "source")?.id).toBe("cams");
  expect(keyFunction("CAM3", "timeline")?.id).toBe("cams");
  expect(keyFunction("TRIM IN", "timeline")?.id).toBe("trim");
  expect(keyFunction("ESC", "source")?.text).toBe(keyFunction("ESC", "timeline")?.text);
  expect(keyFunction("SYNC BIN", "source")).toBeNull();
  expect(keyFunction("SYNC BIN", "timeline")).toBeNull();
});

test("the list of a mode holds only what does something there", () => {
  const timeline = entriesFor("timeline").map(({ id }) => id);
  expect(timeline).toContain("transitions");
  expect(timeline).not.toContain("insert");
  expect(entriesFor("source").map(({ id }) => id)).not.toContain("split");
});

test("a key's label in two lines at most", () => {
  expect(labelLines("IN")).toEqual(["IN"]);
  expect(labelLines("SMART INSRT")).toEqual(["SMART", "INSRT"]);
  expect(labelLines("PLACE ON TOP")).toEqual(["PLACE ON", "TOP"]);
});
