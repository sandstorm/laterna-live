import { expect, test } from "vitest";
import type { SpeedEditorInput, SpeedEditorKey } from "../../../generated/index.ts";
import { QUARTER_TURN_UNITS } from "../../../core/speed-editor/speed-editor.ts";
import { changes, DEGREES_PER_STEP } from "./input-changes.ts";
import { DOUBLE_MS, follow, settle, shuttling, START, wheelOf, type Deck, type Happened } from "./key-map.ts";
import { batteryText, isLow } from "./battery.ts";
import { lights } from "./lights.ts";
import { gain, GEAR, isSlow, paced, shuttleSpeed } from "./wheel-gear.ts";

const input = (presses: SpeedEditorInput["presses"], jog = 0): SpeedEditorInput => ({ device: "Speed Editor", link: "usb", battery: null, held: [], presses, jog, shuttle: 0, reports: { sum: 0, count: 0 } });
const actions = (run: { action: string; args: readonly unknown[] }[]) => run.map(({ action, args }) => [action, ...args]);
const NOTHING: Happened = { pressed: [], held: [], steps: 0, shuttle: 0, at: 0, pace: null };

/** Runs what happened one after the other: the actions of each, and the deck at the end. */
function play(...all: Partial<Happened>[]): { deck: Deck; runs: unknown[][][] } {
  let deck = START;
  const runs = all.map((happened) => {
    const next = follow(deck, { ...NOTHING, ...happened });
    deck = next.deck;
    return actions(next.run);
  });
  return { deck, runs };
}

const degrees = (angle: number) => (angle / 90) * QUARTER_TURN_UNITS;

test("every press counts, also two between two states; the wheel in its steps", () => {
  const now = changes(input({ cut: 1 }), input({ cut: 3, split: 1 }, 2 * DEGREES_PER_STEP));
  expect(now).toEqual({ pressed: ["cut", "cut", "split"], steps: 2 });
  expect(changes(input({ cut: 5 }), input({ cut: 1 })).pressed).toEqual([]);
});

test("JOG: a step a frame when turned slowly, faster when turned fast; SCRL the same in coarse steps", () => {
  const slow = paced(null, 1, 0);
  expect([gain(slow), isSlow(slow)]).toEqual([1, true]);
  let fast = slow;
  for (let at = 16; at < 200; at += 16) fast = paced(fast, 1, at);
  expect(fast.stepsPerSecond).toBeGreaterThan(40);
  expect([gain(fast) > 4, gain(fast) <= GEAR.most, isSlow(fast)]).toEqual([true, true, false]);
  expect(paced(fast, 1, 1000).stepsPerSecond, "after a pause it starts slow").toBeLessThan(GEAR.slowBelow);
  expect(play({ steps: 2, pace: slow }).runs).toEqual([[["timeline.nudge", 2, false, true]]]);
  expect(play({ pressed: ["scroll"] }, { steps: -1, pace: fast }).runs[1]).toEqual([["timeline.nudge", -gain(fast), true, false]]);
});

test("SHTL: the wheel says where it stands; the angle sets the speed; STOP/PLAY stops it until it is back in the middle", () => {
  expect([shuttleSpeed(degrees(1)), shuttleSpeed(degrees(35)), shuttleSpeed(degrees(-44)), shuttleSpeed(degrees(89))]).toEqual([0, 1, -2, 64]);
  expect(shuttleSpeed(degrees(4)), "just off the middle: about a quarter").toBeLessThan(0.35);
  const { deck } = play({ pressed: ["shuttle"] });
  expect([wheelOf(START), wheelOf(deck)]).toEqual(["relative", "absolute"]);
  expect(play({ pressed: ["shuttle"] }, { steps: 3 }).runs[1], "steps do not move it").toEqual([]);
  expect(shuttling(deck, degrees(53))).toBe(4);
  const stopped = follow(deck, { ...NOTHING, pressed: ["stopPlay"], shuttle: degrees(53) });
  expect([stopped.run, shuttling(stopped.deck, degrees(53))]).toEqual([[], 0]);
  const back = follow(stopped.deck, { ...NOTHING, shuttle: 0 }).deck;
  expect(shuttling(back, degrees(53)), "back in the middle: it goes again").toBe(4);
  expect(actions(follow(START, { ...NOTHING, pressed: ["stopPlay"] }).run)).toEqual([["timeline.play"]]);
});

test("an edit key works while held: down begins, the wheel edits, up confirms", () => {
  const held = (...keys: SpeedEditorKey[]) => ({ held: keys });
  const { deck, runs } = play({ pressed: ["trimOut"], ...held("trimOut") }, { ...held("trimOut"), steps: 5 }, held());
  expect(runs).toEqual([[["timeline.holdWheelEdit", "trimOut"]], [["timeline.wheelEdit", "trimOut", 5]], [["timeline.endWheelEdit"]]]);
  expect([deck.editing, deck.navigation]).toEqual([null, "jog"]);
  const shuttle = play({ pressed: ["shuttle"] }, { pressed: ["transitionDuration"], ...held("transitionDuration") });
  expect([shuttle.deck.editing, wheelOf(shuttle.deck)], "the wheel counts steps while it edits").toEqual(["transitionDuration", "relative"]);
  const quick = play({ pressed: ["roll"], ...held("roll"), steps: 2 });
  expect(quick.runs[0], "a turn that came with the key").toEqual([["timeline.holdWheelEdit", "roll"], ["timeline.wheelEdit", "roll", 2]]);
});

test("double presses: ROLL twice and held is SLIDE, SPLIT twice and held is MOVE, ESC twice is UNDO, FULL VIEW twice is RVW", () => {
  const twice = (key: SpeedEditorKey, gap = 100) => play({ pressed: [key], held: [key], at: 0 }, { held: [], at: 50 }, { pressed: [key], held: [key], at: gap });
  expect(twice("roll").runs[2]).toEqual([["timeline.holdWheelEdit", "slide"]]);
  expect(twice("roll", DOUBLE_MS + 1).runs[2], "too late: a roll again").toEqual([["timeline.holdWheelEdit", "roll"]]);
  const move = twice("split");
  expect([move.runs[0], move.runs[2], move.deck.editing, move.deck.waiting]).toEqual([[], [["timeline.holdWheelEdit", "move"]], "move", null]);
  expect(twice("escape").runs.flat()).toEqual([["timeline.clearMarks"], ["timeline.undo"]]);
  expect(play({ pressed: ["escape", "escape", "escape", "escape"] }).runs[0], "each further double press: once more").toEqual([["timeline.clearMarks"], ["timeline.undo"], ["timeline.clearMarks"], ["timeline.undo"]]);
  expect(twice("fullView").runs.flat()).toEqual([["timeline.fullView"], ["timeline.fullView"], ["timeline.review"]]);
  expect(twice("transitionDuration").runs[2]).toEqual([["timeline.setTransition"], ["timeline.holdWheelEdit", "transitionDuration"]]);
  expect(twice("cut").runs.flat(), "a key without a double press does its work twice").toEqual([["timeline.cut"], ["timeline.cut"]]);
});

test("SPLIT once waits whether a second press follows, then splits", () => {
  const { deck } = play({ pressed: ["split"], at: 1000 });
  expect(settle(deck, 1000 + DOUBLE_MS - 1).run).toEqual([]);
  const settled = settle(deck, 1000 + DOUBLE_MS);
  expect([actions(settled.run), settled.deck.waiting]).toEqual([[["timeline.splitOrJoin"]], null]);
});

test("the lights: the wheel's way, SNAP, the cut at the Smart Indicator, the source's CAM", () => {
  const facts = { isOpen: true, snaps: true, playing: false, source: { column: 1 }, cut: "dissolve" as const };
  expect(lights(START, facts)).toEqual(["jog", "snap", "dissolve", "cam2"]);
  expect(lights({ ...START, editing: "trimIn" }, { ...facts, snaps: false, source: null, cut: null })).toEqual([]);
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
