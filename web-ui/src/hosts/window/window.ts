import { Disposable } from "../../core/disposable/disposable.ts";
import { EventEmitter } from "../../core/event-emitter/event-emitter.ts";
import { html } from "../dom/dom.ts";
import { insertInOrder } from "./insert-in-order.ts";
import { Flyouts, type Flyout } from "./flyouts.ts";
import { LiveScreen } from "./live-screen.ts";
import { LOGO } from "./logo.ts";
import { ScreenTabs } from "./screen-tabs.ts";
import "./window.css";

/** The screens behind one tab of the top bar: they have a second row of tabs under it. */
export interface ScreenGroup {
  readonly id: string;
  readonly title: string;
  /** Its place among the tabs of the top bar (lower first). */
  readonly order: number;
}

/** What is set up before a show, not played in it. */
export const SETUP: ScreenGroup = { id: "setup", title: "Setup", order: 30 };

/** A screen of the page, with a tab in the top bar or in the row of its group. */
export interface Screen {
  readonly id: string;
  readonly title: string;
  readonly group?: ScreenGroup;
  /** The tab's tooltip. */
  readonly hint?: string;
  /** Its place among the tabs of its row (lower first). */
  readonly order: number;
  readonly element: HTMLElement;
  /** The keys that play the show (cues, CUT, AUTO) mean the same here as on the live screen. */
  readonly takesShowKeys?: boolean;
  /** It changes the installation: locked but in setup mode (`lockScreens`), all but what is marked `data-always-open`. */
  readonly needsSetup?: boolean;
}

/**
 * The places an extension puts something: the top bar, the live screen's grid, the column of buttons at its right, the
 * desk under it, the menu (Laterna's sign), and in Setup the screen for what holds for the whole show and the bar under the
 * screens that need setup.
 */
export type Area = "topbar" | "grid" | "side" | "desk" | "menu" | "show" | "setupbar";

/** The live screen, made of the areas "grid", "side" and "desk". */
export const LIVE = "live";
/** The screen of the area "show". */
export const SHOW = "show";
/** How long a message stays (ms). */
const MESSAGE_MS = 10_000;

/** The page: the top bar with the screens' tabs, the areas, one flyout at a time, and messages. */
export class AppWindow {
  readonly #flyouts = new Flyouts();
  readonly #live = new LiveScreen();
  readonly #screens = new Map<string, Screen>();
  readonly #tabs = new ScreenTabs((id) => this.showScreen(id));
  readonly #screenChanged = new EventEmitter<string>();
  readonly #menuOpened = new EventEmitter<void>();
  readonly #sign: HTMLElement;
  readonly #menu = html`<div class="menu"></div>`;
  readonly #ofShow = html`<section class="window__show"></section>`;
  readonly #topbar: HTMLElement;
  readonly #body = html`<main class="window__screens"></main>`;
  readonly #setupBar = html`<div class="window__setup-bar" hidden></div>`;
  readonly #lockedPressed = new EventEmitter<void>();
  #isLocked = false;
  readonly #message = html`<div class="window__message" role="status"></div>`;
  readonly #offline = html`<b class="topbar__offline" role="status" data-order="89" hidden>Switcher not reachable</b>`;
  #screen: string;
  #messageEnds: ReturnType<typeof setTimeout> | undefined;

  /** `screen`: the one shown first. */
  constructor(root: HTMLElement, screen: string) {
    this.#screen = screen;
    this.#sign = html`<button class="topbar__sign opens" aria-label="menu" title="editor, times, windows, log" onclick=${() => this.openMenu()}>${LOGO()}</button>`;
    this.#topbar = html`<header class="topbar">${this.#sign}${this.#tabs.top}<span class="topbar__space" data-order="80"></span>${this.#offline}</header>`;
    // (a press on an inert part arrives at the screen around it)
    this.#body.addEventListener("click", ({ target }) => this.#pressed(target));
    root.replaceChildren(this.#topbar, this.#tabs.ofGroup, this.#body, this.#setupBar, this.#message);
    this.registerScreen({ id: LIVE, title: "Live", order: 0, element: this.#live.element, takesShowKeys: true });
    this.registerScreen({ id: SHOW, title: "Show", group: SETUP, needsSetup: true, hint: "frame rate, folders of scenes, another show, a tablet", order: 30, element: this.#ofShow });
    // (an on-screen keyboard pushes the page up; it stays there without this)
    document.addEventListener("focusout", () => scrollTo(0, 0));
  }

  get screen(): string {
    return this.#screen;
  }

  /** Whether the keys that play the show mean that on the screen shown now. */
  get takesShowKeys(): boolean {
    return this.#screens.get(this.#screen)?.takesShowKeys ?? false;
  }

  /** Whether the screen shown now changes the installation. */
  get needsSetup(): boolean {
    return this.#screens.get(this.#screen)?.needsSetup ?? false;
  }

  /** After another screen is shown. */
  readonly onDidChangeScreen = this.#screenChanged.event;

  /** After the menu was opened: what is drawn only while it is seen draws itself then. */
  readonly onDidOpenMenu = this.#menuOpened.event;

  /** After a press on a locked screen, which does nothing. */
  readonly onDidPressLocked = this.#lockedPressed.event;

  registerScreen(screen: Screen): Disposable {
    this.#screens.set(screen.id, screen);
    const tab = this.#tabs.add(screen);
    this.#body.append(screen.element);
    this.#drawScreens();
    return new Disposable(() => {
      this.#screens.delete(screen.id);
      tab.dispose();
      screen.element.remove();
    });
  }

  showScreen(id: string): void {
    if (id === this.#screen) return;
    this.#screen = id;
    this.closeFlyout();
    this.#drawScreens();
    this.#screenChanged.fire(id);
  }

  /** The screens that need setup can be looked at only, or are open. */
  lockScreens(locked: boolean): void {
    this.#isLocked = locked;
    this.#drawScreens();
  }

  /** Puts `element` into `area`, the lower `order` first. */
  addTo(area: Area, element: HTMLElement, order: number): Disposable {
    insertInOrder(this.#areaElement(area), element, order);
    this.#drawScreens();
    return new Disposable(() => element.remove());
  }

  /**
   * Opens `content` over the page beside `anchor`, instead of what was open; null when it was open there already: the
   * same button closes it again.
   */
  openFlyout(anchor: HTMLElement, content: Node): Flyout | null {
    return this.#flyouts.open(anchor, content);
  }

  /** The menu (Laterna's sign); open already, it closes. */
  openMenu(): void {
    const flyout = this.openFlyout(this.#sign, this.#menu);
    if (!flyout) return;
    this.#menuOpened.fire();
    flyout.place();
  }

  /** Whether one is open. */
  get hasFlyout(): boolean {
    return this.#flyouts.isOpen;
  }

  closeFlyout(): void {
    this.#flyouts.close();
  }

  /** The grid's rows as high as wanted, or lower where the desk needs the room: after what is on the desk changed. */
  fitRows(): void {
    this.#live.fitRows();
  }

  /** Says something under the page for a while (an error of the show). */
  showMessage(text: string): void {
    clearTimeout(this.#messageEnds);
    this.#message.textContent = text;
    this.#messageEnds = setTimeout(() => (this.#message.textContent = ""), MESSAGE_MS);
  }

  setOnline(online: boolean): void {
    this.#offline.hidden = online;
  }

  #areaElement(area: Area): HTMLElement {
    if (area === "topbar") return this.#topbar;
    if (area === "show") return this.#ofShow;
    if (area === "setupbar") return this.#setupBar;
    return area === "menu" ? this.#menu : this.#live[area];
  }

  #pressed(target: EventTarget | null): void {
    const screen = this.#screens.get(this.#screen);
    if (this.#isLocked && this.needsSetup && target === screen?.element) this.#lockedPressed.fire();
  }

  #drawScreens(): void {
    for (const [id, screen] of this.#screens) {
      screen.element.hidden = id !== this.#screen;
      // (its parts, not itself: it still scrolls)
      if (screen.needsSetup) for (const part of screen.element.children) (part as HTMLElement).inert = this.#isLocked && !part.hasAttribute("data-always-open");
    }
    this.#setupBar.hidden = !this.needsSetup;
    this.#setupBar.inert = this.#isLocked;
    this.#tabs.show(this.#screen);
  }
}
