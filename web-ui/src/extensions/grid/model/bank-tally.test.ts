import { expect, test } from "vitest";
import type { Me } from "../../../generated/index.ts";
import { bankTally } from "./bank-tally.ts";

const me = (more: Partial<Me>) => ({ program: null, preview: null, dsks: [], transitionPosition: null, ...more }) as unknown as Me;
const on = (scene: string) => ({ scene }) as Me["program"];

test("a bank is red with a scene of it on program, green with one on preview", () => {
  const bank = ["g/a", null, "g/b"];
  expect(bankTally(me({}), bank)).toEqual({ program: false, preview: false });
  expect(bankTally(me({ program: on("g/a") }), bank)).toEqual({ program: true, preview: false });
  expect(bankTally(me({ preview: on("g/b") as Me["preview"] }), bank)).toEqual({ program: false, preview: true });
  expect(bankTally(me({ preview: on("g/b") as Me["preview"], transitionPosition: 0.5 }), bank).program).toBe(true);
  expect(bankTally(me({ program: on("g/other") }), bank).program).toBe(false);
});

test("keys count too: on air red, armed green", () => {
  const key = (more: object) => ({ source: "g/a", level: 0, tie: false, ...more }) as unknown as Me["dsks"][number];
  expect(bankTally(me({ dsks: [key({ level: 1 })] }), ["g/a"]).program).toBe(true);
  expect(bankTally(me({ dsks: [key({ tie: true })] }), ["g/a"]).preview).toBe(true);
});
