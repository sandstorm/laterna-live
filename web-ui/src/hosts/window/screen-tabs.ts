import { Disposable } from "../../core/disposable/disposable.ts";
import { html } from "../dom/dom.ts";
import { insertInOrder } from "./insert-in-order.ts";
import type { Screen, ScreenGroup } from "./window.ts";

/** The tabs of one group. */
interface GroupTabs {
  readonly tab: HTMLElement;
  readonly row: HTMLElement;
  /** The screens of the group by their place, and the one shown last. */
  readonly screens: Screen[];
  last: string | null;
}

/** The screens' tabs: one per screen or group in the top bar, and under it the row of the group that is shown. */
export class ScreenTabs {
  readonly #open: (screen: string) => void;
  readonly #tabs = new Map<string, HTMLElement>();
  readonly #groups = new Map<string, GroupTabs>();
  readonly top = html`<div class="topbar__tabs"></div>`;
  readonly ofGroup = html`<nav class="subtabs"></nav>`;

  /** `open`: a tab was tapped. */
  constructor(open: (screen: string) => void) {
    this.#open = open;
  }

  add(screen: Screen): Disposable {
    const { id, title, hint, order, group } = screen;
    const tab = html`<button class=${group ? "subtabs__tab" : "topbar__tab"} title=${hint ?? null} onclick=${() => this.#open(id)}>${title}</button>`;
    this.#tabs.set(id, tab);
    if (group) this.#addToGroup(this.#groups.get(group.id) ?? this.#addGroup(group), screen, tab);
    else insertInOrder(this.top, tab, order);
    return new Disposable(() => {
      this.#tabs.delete(id);
      tab.remove();
      if (group) this.#removeFromGroup(group.id, screen);
    });
  }

  /** Marks the tab of `screen`, and its group's with the group's row. */
  show(screen: string): void {
    for (const [id, tab] of this.#tabs) mark(tab, id === screen);
    let hasRow = false;
    for (const group of this.#groups.values()) {
      const shown = group.screens.some(({ id }) => id === screen);
      if (shown) group.last = screen;
      hasRow ||= shown;
      mark(group.tab, shown);
      group.row.hidden = !shown;
    }
    this.ofGroup.hidden = !hasRow;
  }

  /** A group's tab opens the screen that was shown last, else its first. */
  #addGroup({ id, title, order }: ScreenGroup): GroupTabs {
    const open = () => {
      const { last, screens } = this.#groups.get(id)!;
      this.#open(last ?? screens[0].id);
    };
    const tab = html`<button class="topbar__tab" onclick=${open}>${title}</button>`;
    const group: GroupTabs = { tab, row: html`<div class="subtabs__row"></div>`, screens: [], last: null };
    this.#groups.set(id, group);
    insertInOrder(this.top, tab, order);
    this.ofGroup.append(group.row);
    return group;
  }

  #addToGroup(group: GroupTabs, screen: Screen, tab: HTMLElement): void {
    group.screens.push(screen);
    group.screens.sort((a, b) => a.order - b.order);
    insertInOrder(group.row, tab, screen.order);
  }

  #removeFromGroup(id: string, screen: Screen): void {
    const group = this.#groups.get(id)!;
    group.screens.splice(group.screens.indexOf(screen), 1);
    if (group.last === screen.id) group.last = null;
    if (group.screens.length) return;
    this.#groups.delete(id);
    group.tab.remove();
    group.row.remove();
  }
}

function mark(tab: HTMLElement, shown: boolean): void {
  tab.classList.toggle("topbar__tab--shown", shown && tab.classList.contains("topbar__tab"));
  tab.classList.toggle("subtabs__tab--shown", shown && tab.classList.contains("subtabs__tab"));
  tab.setAttribute("aria-pressed", String(shown));
}
