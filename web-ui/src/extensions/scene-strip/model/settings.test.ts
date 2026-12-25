import { expect, test } from "vitest";
import type { SceneLook } from "../../../generated/index.ts";
import { testScene } from "../../../testing/testing.ts";
import { changedSettings, lookNamed, settingsOf } from "./settings.ts";

/** The settings as the strip writes them: title and the choice made. */
function inWords(look: SceneLook, more = {}): Record<string, string> {
  return Object.fromEntries(settingsOf(testScene("g/s1", { look, ...more })).map(({ title, choices, chosen }) => [title, choices[chosen].label]));
}

/** The settings that are not as usual, of a scene that usually restarts on take, or not. */
const changed = (look: SceneLook, usuallyRestarts = false) =>
  changedSettings(testScene("g/s1", { look, usuallyRestarts })).map(({ title }) => title);

/** The look after choosing `label` in the setting `title`. */
function choosing(look: SceneLook, title: string, label: string, more = {}): SceneLook {
  return settingsOf(testScene("g/s1", { look, ...more })).find((setting) => setting.title === title)!.choices.find((choice) => choice.label === label)!.look;
}

test("a scene with nothing set", () => {
  expect(inWords({ role: "background" })).toEqual({ "on take": "keep running", automix: "may pick it", "frame rate": "every frame", resolution: "full" });
});

test("automix never picks a key: it is not asked", () => {
  expect(inWords({ role: "key" }, { usuallyRestarts: true })).toEqual({ "on take": "restart", "frame rate": "every frame", resolution: "full" });
});

test("a cap and a smaller picture bring a setting of their own", () => {
  expect(inWords({ role: "background", frameRateCap: { fps: 12, blend: false }, renderScale: { div: 4, dither: true } })).toMatchObject({
    "frame rate": "12/s", "between renders": "hold", resolution: "quarter", dither: "noise",
  });
});

test("a choice changes its field only, and the default takes the field away", () => {
  const look: SceneLook = { role: "background", automix: false, frameRateCap: { fps: 10, blend: false } };
  expect(choosing(look, "automix", "may pick it")).toEqual({ role: "background", frameRateCap: { fps: 10, blend: false } });
  expect(choosing(look, "frame rate", "5/s")).toEqual({ ...look, frameRateCap: { fps: 5, blend: false } });
  expect(choosing(look, "frame rate", "every frame")).toEqual({ role: "background", automix: false });
  expect(choosing(look, "resolution", "half")).toEqual({ ...look, renderScale: { div: 2, dither: false } });
});

test("a name of its own; the catalog's name is none", () => {
  const scene = testScene("g/s1", { look: { role: "background", name: "Opener" } });
  expect(lookNamed(scene, "Closer").name).toBe("Closer");
  expect(lookNamed(scene, "s1")).toEqual({ role: "background" });
  expect(lookNamed(scene, "")).toEqual({ role: "background" });
});

test("only what somebody changed counts as changed", () => {
  expect(changed({ role: "background" })).toEqual([]);
  expect(changed({ role: "background" }, true)).toEqual([]);
  expect(changed({ role: "background", autoRestart: true }, true)).toEqual([]);
  expect(changed({ role: "background", autoRestart: false }, true)).toEqual(["on take"]);
  expect(changed({ role: "key", autoRestart: false }, true)).toEqual(["on take"]);
  expect(changed({ role: "background", automix: false, frameRateCap: { fps: 10, blend: true } })).toEqual(["automix", "frame rate"]);
});

test("the usual restart is no field of the look", () => {
  expect(choosing({ role: "background", autoRestart: true }, "on take", "keep running")).toEqual({ role: "background" });
});

test("a scene that usually restarts, set to keep running, stays so when that is chosen again", () => {
  const look: SceneLook = { role: "background", autoRestart: false };
  expect(choosing(look, "on take", "keep running", { usuallyRestarts: true })).toEqual(look);
});
