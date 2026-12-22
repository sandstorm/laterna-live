import { expect, test } from "vitest";
import type { SpeedEditorInput } from "../../../generated/index.ts";
import { changes, RAW_PER_STEP } from "./input-changes.ts";
import { press, shuttleSpeed, START, turn, WHEEL, type Deck } from "./key-map.ts";
import { batteryText, isLow } from "./battery.ts";
import { lights } from "./lights.ts";

const input = (presses: SpeedEditorInput["presses"], jog = 0): SpeedEditorInput => ({ device: "Speed Editor", link: "usb", battery: null, held: [], presses, jog });
const actions = (run: { action: string; args: readonly unknown[] }[]) => run.map(({ action, args }) => [action, ...args]);

test("every press counts, also two between two states; the wheel in its steps", () => {
  const now = changes(input({ cut: 1 }), input({ cut: 3, split: 1 }, 2 * RAW_PER_STEP));
  expect(now).toEqual({ pressed: ["cut", "cut", "split"], steps: 2 });
  expect(changes(input({ cut: 5 }), input({ cut: 1 })).pressed).toEqual([]);
});

test("the wheel moves the playhead as JOG, SCRL and SHTL say", () => {
  expect(actions(turn(START, 10, "timeline").run)).toEqual([["timeline.seekBy", 10 * WHEEL.jog]]);
  const scroll = press(START, "scroll", 0).deck;
  expect(actions(turn(scroll, -2, "timeline").run)).toEqual([["timeline.seekBy", -2 * WHEEL.scroll]]);
  const shuttle = press(START, "shuttle", 100).deck;
  expect(turn(shuttle, 8, "timeline").run).toEqual([]);
  expect(shuttleSpeed(shuttle, 108)).toBe(2);
  expect(shuttleSpeed(shuttle, 10_000)).toBe(WHEEL.fastestShuttle);
  const stopped = press(shuttle, "stopPlay", 108);
  expect([stopped.run, shuttleSpeed(stopped.deck, 108)]).toEqual([[], 0]);
  expect(actions(press(stopped.deck, "stopPlay", 108).run)).toEqual([["timeline.play"]]);
});

test("a trim key gives the wheel to the clip's edge until it is pressed again or ESC", () => {
  const trimming = press(START, "trimOut", 0);
  expect(actions(trimming.run)).toEqual([["timeline.endWheelEdit"]]);
  expect(actions(turn(trimming.deck, 5, "timeline").run)).toEqual([["timeline.wheelEdit", "trimOut", 5 * WHEEL.jog]]);
  expect(press(trimming.deck, "trimOut", 0).deck.wheel).toBe("jog");
  const back = press(press(trimming.deck, "roll", 0).deck, "escape", 0);
  expect([back.deck.wheel, actions(back.run)]).toEqual(["jog", [["timeline.endWheelEdit"], ["timeline.clearMarks"]]]);
});

test("in Source mode the wheel goes from scene to scene, the CAM keys pick one, the edit keys put it in", () => {
  let deck: Deck = START;
  const steps = [4, 4, 5];
  const run = steps.flatMap((by) => {
    const next = turn(deck, by, "source");
    deck = next.deck;
    return actions(next.run);
  });
  expect(run).toEqual([["timeline.stepSource", 1], ["timeline.stepSource", 1]]);
  expect(actions(press(START, "cam3", 0).run)).toEqual([["timeline.pickSource", 2]]);
  expect(actions(press(START, "placeOnTop", 0).run)).toEqual([["timeline.putSource", "placeOnTop"]]);
  expect(press(START, "audioLevel", 0).run).toEqual([]);
});

test("the lights: the wheel's way, SNAP, the cut at the playhead, the source's CAM", () => {
  const facts = { isOpen: true, snaps: true, playing: false, source: { column: 1 }, cut: "dissolve" as const };
  expect(lights(START, facts)).toEqual(["jog", "snap", "dissolve", "cam2"]);
  expect(lights(press(START, "trimIn", 0).deck, { ...facts, snaps: false, source: null, cut: null })).toEqual([]);
  expect(lights(START, { ...facts, isOpen: false })).toEqual([]);
  expect(lights(START, null)).toEqual([]);
});

test("the battery only over Bluetooth; red when low and not charging", () => {
  const over = (link: SpeedEditorInput["link"], level: number, charging = false) => ({ ...input({}), link, battery: { level, charging } });
  expect(batteryText(over("usb", 50))).toBe("");
  expect(batteryText(over("bluetooth", 80))).toBe("80 %");
  expect(batteryText(over("bluetooth", 10, true))).toBe("10 % ⚡");
  expect([isLow(over("bluetooth", 10)), isLow(over("bluetooth", 10, true)), isLow(over("usb", 10))]).toEqual([true, false, false]);
});
