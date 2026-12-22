import { expect, test } from "vitest";
import type { Timeline } from "../../../../generated/index.ts";
import { asEdit, smartEdit } from "./smart-edit.ts";

const clip = (id: number, start: number, length: number) => ({ id, start, length, scene: "g/a", fade: 0, fadeOut: 0 });
const STAGE = { me: "STAGE" };
const KEY = { me: "STAGE", dsk: 0 };
const timeline: Timeline = {
  version: 1,
  songs: [],
  presets: {},
  tracks: [
    { target: STAGE, clips: [clip(1, 0, 4), clip(2, 4, 4), clip(3, 10, 2)] },
    { target: KEY, clips: [clip(4, 5, 1)] },
  ],
};

test("the place nearest the playhead where a clip starts or ends; touching clips make one edit", () => {
  const at = (time: number, targets = [STAGE]) => {
    const edit = smartEdit(timeline, targets, time);
    return edit && [edit.at, edit.before?.id ?? null, edit.after?.id ?? null];
  };
  expect(at(3)).toEqual([4, 1, 2]);
  expect(at(8.6)).toEqual([8, 2, null]);
  expect(at(9.4)).toEqual([10, null, 3]);
  expect(at(0.5)).toEqual([0, null, 1]);
  expect(at(5.2, [KEY, STAGE])).toEqual([5, null, 4]);
  expect(smartEdit(timeline, [{ me: "LED" }], 3)).toBeNull();
});

test("only between two clips is it an edit a dissolve can be on", () => {
  expect(asEdit(smartEdit(timeline, [STAGE], 3)!)?.clip.id).toBe(2);
  expect(asEdit(smartEdit(timeline, [STAGE], 9)!)).toBeNull();
});
