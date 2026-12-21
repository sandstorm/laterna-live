import { expect, test } from "vitest";
import type { Command, ShowMode } from "../../generated/index.ts";
import { Show } from "../../core/show/show.ts";
import type { ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { html } from "../../hosts/dom/dom.ts";
import { AppWindow, SETUP } from "../../hosts/window/window.ts";
import { testState } from "../../testing/testing.ts";
import { setupMode } from "./setup-mode.ts";

function testPage(mode: ShowMode) {
  const sent: Command[] = [];
  const state = testState();
  state.show.mode = mode;
  const show = new Show(state, { deliver: (commands) => sent.push(...commands), nextFrame: (run) => run() });
  const root = html`<div></div>`;
  const window = new AppWindow(root, "routing");
  const [routing, scenes] = [html`<section></section>`, html`<section></section>`];
  window.registerScreen({ id: "routing", title: "Routing", group: SETUP, needsSetup: true, order: 1, element: routing });
  window.registerScreen({ id: "scenes", title: "Scenes", group: SETUP, order: 0, element: scenes });
  setupMode.activate({ show, window, subscriptions: [] } as unknown as ExtensionContext);
  return { sent, root, window, routing, scenes };
}

test("for the show the installation is only looked at; scenes are set up at any time", () => {
  const { root, window, routing, scenes, sent } = testPage("show");
  expect([routing.inert, scenes.inert]).toEqual([true, false]);
  const lock = root.querySelector<HTMLElement>(".window__lock")!;
  expect(lock.hidden).toBe(false);
  window.showScreen("scenes");
  expect(lock.hidden).toBe(true);
  lock.querySelector<HTMLElement>("button")!.click();
  expect(sent).toEqual([{ do: "setMode", mode: "setup" }]);
  expect(routing.inert).toBe(false);
});

test("in setup mode every screen says so, and a tap ends it", () => {
  const { root, routing, sent } = testPage("setup");
  const sign = root.querySelector<HTMLElement>(".setup-sign")!;
  expect([sign.hidden, routing.inert]).toEqual([false, false]);
  sign.click();
  expect(sent).toEqual([{ do: "setMode", mode: "show" }]);
  expect([sign.hidden, routing.inert]).toEqual([true, true]);
});
