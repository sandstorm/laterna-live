import { describe, expect, it } from "vitest";
import { html } from "../dom/dom.ts";
import { ScreenTabs } from "./screen-tabs.ts";
import { SETUP, type Screen } from "./window.ts";

const screen = (id: string, order: number, group = SETUP): Screen => ({ id, title: id, order, group, element: html`<div></div>` });
const labels = (parent: Element) => [...parent.querySelectorAll("button")].map((button) => button.textContent);

describe("a group of screens", () => {
  it("has one tab in the top bar, which opens the screen shown last", () => {
    const opened: string[] = [];
    const tabs = new ScreenTabs((id) => opened.push(id));
    tabs.add(screen("show", 30));
    tabs.add(screen("scenes", 10));
    tabs.add({ ...screen("live", 0), group: undefined });
    expect([labels(tabs.top), labels(tabs.ofGroup)]).toEqual([["live", "Setup"], ["scenes", "show"]]);
    const setup = tabs.top.querySelectorAll("button")[1];
    setup.click();
    tabs.show("show");
    expect([setup.getAttribute("aria-pressed"), tabs.ofGroup.hidden]).toEqual(["true", false]);
    tabs.show("live");
    expect([setup.getAttribute("aria-pressed"), tabs.ofGroup.hidden]).toEqual(["false", true]);
    setup.click();
    expect(opened).toEqual(["scenes", "show"]);
  });

  it("goes with its last screen", () => {
    const tabs = new ScreenTabs(() => {});
    tabs.add(screen("scenes", 10)).dispose();
    expect(labels(tabs.top)).toEqual([]);
  });
});
