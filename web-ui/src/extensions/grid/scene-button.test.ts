import { expect, test } from "vitest";
import type { Scene } from "../../generated/index.ts";
import { Show } from "../../core/show/show.ts";
import { testState } from "../../testing/testing.ts";
import { sceneButton } from "./scene-button.ts";

test("a timeline says that it is one, on PGM and PVW", () => {
  const state = testState();
  const [scene, other] = state.show.scenes;
  const show = new Show(state, { deliver: () => {}, nextFrame: () => {} });
  const says = (kind: Scene["kind"], row: "pgm" | "pvw") => !!sceneButton(show, { scene: { ...scene, kind }, row }).textContent?.includes("TIMELINE");
  expect([says("timeline", "pgm"), says("timeline", "pvw"), says(other.kind, "pvw")]).toEqual([true, true, false]);
});
