import { expect, test, vi } from "vitest";
import type { Command, Param, Scene } from "../../generated/index.ts";
import { Show } from "../../core/show/show.ts";
import { Controls } from "../../hosts/controls/controls.ts";
import { html } from "../../hosts/dom/dom.ts";
import { testScene, testState } from "../../testing/testing.ts";
import { StripView } from "./strip-view.ts";

const speed: Param = { name: "speed", label: "speed", kind: "float", min: 0, max: 2, default: 1 };
const mirror: Param = { name: "mirror", label: "mirror", kind: "bool", default: false };

/** A strip with the scene "g/s0" selected. */
function testStrip(more: Partial<Scene>) {
  const sent: Command[] = [];
  const state = testState();
  state.show.scenes[0] = testScene("g/s0", more);
  state.show.selected = "g/s0";
  const show = new Show(state, { deliver: (commands) => sent.push(...commands), nextFrame: (run) => run() });
  const controls = new Controls();
  const opened: string[][] = [];
  const view = new StripView(show, controls, (_, items) => opened.push(items.map(({ label }) => label)));
  return { show, controls, view, sent, opened };
}

test("the faders alone under the scene, as on the APC; the other controls in the column at the right", () => {
  const { view } = testStrip({ params: [mirror, speed] });
  view.draw();
  const params = (where: string) => [...view.element.querySelectorAll<HTMLElement>(`${where} .control`)].map((control) => control.dataset.param);
  expect([params(".scene-strip__controls"), params(".strip-head__others")]).toEqual([["speed"], ["mirror"]]);
});

test("the controls stay while only values change", () => {
  const { view, show } = testStrip({ params: [speed] });
  expect(view.draw()).toBe(true);
  const fader = view.element.querySelector(".fader");
  show.receive({ controls: { "g/s0": { values: { speed: 2 } } } });
  expect(view.draw()).toBe(false);
  expect(view.element.querySelector(".fader")).toBe(fader);
  expect(view.element.querySelector(".control__value")!.textContent).toBe("2.00");
});

test("the APC's faders are marked only while it plays this scene", () => {
  const { view, show } = testStrip({ params: [speed] });
  const faders = [{ label: "speed", value: 0.5, hardware: 0.2, pickedUp: false }];
  const numberWith = (selected: string, firstColumn = 0) => {
    show.receive({ live: { ...show.state.live, controller: { device: "APC", me: "STAGE", bank: 0, firstColumn, selected, faders } } });
    view.draw();
    return view.element.querySelector(".fader-number")!.textContent;
  };
  expect(numberWith("g/s0")).toBe("fader 1");
  expect(numberWith("g/s1")).toBe("");
  expect(numberWith("g/s0", 8), "Shift is held: it has the faders 9 to 16").toBe("");
});

test("what an extension adds for a scene is there instead of saying that it has no controls", () => {
  const { view, controls } = testStrip({ kind: "timeline" });
  view.draw();
  expect(view.element.textContent).toContain("No controls.");
  const sync = vi.fn();
  controls.registerSceneExtra((scene) => (scene.kind === "timeline" ? { element: html`<div>play</div>`, sync } : null));
  view.forget();
  view.draw();
  expect(view.element.textContent).toContain("play");
  expect(view.element.textContent).not.toContain("No controls.");
  expect(sync).toHaveBeenCalled();
});

test("reset goes to the scene that is shown", () => {
  const { view, sent } = testStrip({ params: [speed] });
  view.draw();
  view.element.querySelector<HTMLElement>(".strip-head__reset")!.click();
  expect(sent).toEqual([{ scene: "g/s0", do: "reset" }]);
});

test("a tap on a control's name opens its menu, when there is something in it", () => {
  const { view, controls, opened } = testStrip({ params: [speed, mirror] });
  controls.registerControlMenu((_, param) => (param.name === "speed" ? { label: "Pin", isOn: false, act: () => {} } : null));
  view.draw();
  const name = (param: string) => view.element.querySelector<HTMLElement>(`[data-param="${param}"] .control__name`)!;
  name("speed").click();
  name("mirror").click();
  expect(opened).toEqual([["Pin"]]);
});
