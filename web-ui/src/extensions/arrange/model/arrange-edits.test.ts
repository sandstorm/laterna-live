import { expect, test } from "vitest";
import type { Arrangement, UiState } from "../../../generated/index.ts";
import { banksOf } from "../../../core/banks/banks.ts";
import { testScene, testState } from "../../../testing/testing.ts";
import { rowsBadge, scenesBeyond, withBankName, withColumns, withReset, withSlots } from "./arrange-edits.ts";

const NO_SCENES = Array<string | null>(8).fill(null);

function arranged(arrangement: Partial<Arrangement>, sceneCount = 8): UiState {
  const state = testState();
  const scenes = Array.from({ length: sceneCount }, (_, k) => testScene(`g/s${k}`));
  return { ...state, show: { ...state.show, scenes, arrangement: { ...state.show.arrangement, ...arrangement } } };
}
const stage = (state: UiState) => state.live.mes[0];

test("fewer columns hide scenes and keep them", () => {
  const row = [...Array(9).fill(null), "g/s1", null, null];
  const state = arranged({ banks: { STAGE: { cols: 12, slots: [row], names: ["intro"] } } });
  const fewer = arranged(withColumns(state, stage(state), 8));
  expect(scenesBeyond(state, stage(state))).toBe(0);
  expect(scenesBeyond(fewer, stage(fewer))).toBe(1);
  expect(fewer.show.arrangement.banks.STAGE.names).toEqual(["intro"]);
  const back = arranged(withColumns(fewer, stage(fewer), 12));
  expect(banksOf(back, stage(back))[0][9]).toBe(1);
});

test("a place taken while columns are hidden leaves the hidden ones alone", () => {
  const state = arranged({ banks: { STAGE: { cols: 8, slots: [[...NO_SCENES, "g/s7"]] } } });
  const next = withSlots(state, stage(state), [["g/s1", ...NO_SCENES.slice(1)]]);
  expect(next.banks.STAGE.slots![0]).toEqual(["g/s1", ...NO_SCENES.slice(1), "g/s7"]);
});

test("a bank is named; the others keep their names, the scenes their places", () => {
  const state = arranged({ banks: { STAGE: { cols: 10, names: ["intro"] } } });
  expect(withBankName(state, stage(state), 2, "end").banks.STAGE).toEqual({ cols: 10, names: ["intro", "", "end", "", "", "", "", ""] });
});

test("RESET: as many columns as all scenes need, no places of its own, the names stay", () => {
  const state = arranged({ banks: { STAGE: { cols: 8, slots: [NO_SCENES], names: ["intro"] } } }, 70);
  expect(withReset(state, stage(state)).banks.STAGE).toEqual({ cols: 10, names: ["intro"] });
  expect(withReset(arranged({}, 200), stage(state)).banks.STAGE.cols).toBe(16);
});

test("RESET: what was hidden for this ME shows again, what is hidden for all gets a button here", () => {
  const buttons = { "*": { pvw: { "g/s2": false } }, STAGE: { pvw: { "g/s1": false, "g/s3": true }, pgm: { "g/s1": false } } };
  const state = arranged({ buttons });
  expect(withReset(state, stage(state)).buttons).toEqual({ "*": buttons["*"], STAGE: { pvw: { "g/s3": true, "g/s2": true }, pgm: { "g/s2": true } } });
});

test("a tile says where its scene has buttons, unless it is just PGM and PVW", () => {
  const state = arranged({ buttons: { STAGE: { dsk1: { "g/s1": true }, pvw: { "g/s2": false } } } });
  const badges = state.show.scenes.slice(0, 3).map((scene) => rowsBadge(state, stage(state), scene));
  expect(badges).toEqual(["", "PGM K1", "off"]);
});
