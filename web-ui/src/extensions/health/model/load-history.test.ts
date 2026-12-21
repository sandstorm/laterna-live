import { expect, test } from "vitest";
import type { Me } from "../../../generated/index.ts";
import { testMe } from "../../../testing/testing.ts";
import { beyondGpu, LoadHistory, recentMean, type LoadSecond } from "./load-history.ts";

const me = (headroom: number | null, gpu = 0.5) => testMe("STAGE", { health: { headroom, load: { gpu } }, gpuParts: { air: 0.2, preview: 0.1 } } as unknown as Partial<Me>);

test("a value a second, of the last minute", () => {
  const history = new LoadHistory();
  history.record(me(0.4), 100);
  history.record(me(0.9), 100);
  history.record(me(null), 101);
  history.record(me(0.3), 102);
  expect(history.lastMinute("STAGE", 102).map(({ second, used }) => [second, used])).toEqual([[100, 0.6], [102, 0.7]]);
  expect(history.lastMinute("STAGE", 160).map(({ second }) => second)).toEqual([102]);
  expect(history.lastMinute("LED", 102)).toEqual([]);
});

test("the GPU's rest is what neither the scenes on air nor preview use", () => {
  const history = new LoadHistory();
  history.record(me(0.4, 0.5), 1);
  history.record(me(0.4, 0.1), 2);
  const [first, second] = history.lastMinute("STAGE", 2);
  expect(first.gpu[2]).toBeCloseTo(0.2);
  expect(second.gpu[2]).toBe(0);
});

const at = (second: number, used: number): LoadSecond => ({ second, used, gpu: [0.2, 0, 0] });

test("the mean of the last five seconds", () => {
  expect(recentMean([])).toBe(null);
  expect(recentMean([at(0, 9), ...[1, 2, 3, 4, 5].map((second) => at(second, second / 10))])!.used).toBeCloseTo(0.3);
});

test("the line for what is not the GPU breaks over a gap in the record", () => {
  const stretches = beyondGpu([at(1, 0.5), at(2, 0.21), at(3, 0.5), at(9, 0.5)]);
  expect(stretches.map((stretch) => stretch.map(({ second }) => second))).toEqual([[1, 3], [9]]);
});
