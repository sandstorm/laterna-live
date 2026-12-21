import type { UiState } from "../../generated/index.ts";
import { confirmInterruption } from "../../hosts/dialog/dialog.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension, ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { dskPanel } from "./dsk-panel.ts";
import { LogView } from "./log-view.ts";
import { toggleFullScreen, toggleWindow, type WindowChange } from "./model/window-change.ts";
import "./show-menu.css";

/** The menu's own things: the editor's link, the DSKs, the switches for the computer's windows, and the log. */
export const showMenu: Extension = {
  id: "show-menu",
  activate(context) {
    links(context);
    dsks(context);
    switches(context);
    windowButtons(context);
    log(context);
  },
};

function links({ show, window, subscriptions }: ExtensionContext): void {
  const element = html`<div class="menu-pair"><a class="menu-pair__link" href="/edit" target="_blank">editor ↗</a></div>`;
  const draw = () => void (element.hidden = !show.state.show.editor);
  subscriptions.push(window.addTo("menu", element, 10), show.onDidChange(["show"], draw));
  draw();
}

function dsks({ show, window, subscriptions }: ExtensionContext): void {
  const panel = dskPanel(show);
  const drawWhenSeen = () => {
    if (panel.element.isConnected) panel.draw();
  };
  subscriptions.push(window.addTo("menu", panel.element, 30), show.onDidChange(["show", "live"], drawWhenSeen), window.onDidOpenMenu(panel.draw));
}

/** What is on or off: marked while it is on. */
function switches({ show, window, subscriptions }: ExtensionContext): void {
  const reload = html`<button class="toggle" onclick=${() => show.send({ do: "setEditorReload", reload: show.state.show.editorReload === "program" ? "preview" : "program" })}>reload on air after save</button>`;
  const draw = () => {
    const { editor, scenes, editorReload } = show.state.show;
    reload.hidden = !editor && scenes.every((scene) => scene.kind === "cables");
    reload.classList.toggle("toggle--on", editorReload === "program");
  };
  subscriptions.push(window.addTo("menu", reload, 50), show.onDidChange(["show"], draw));
  draw();
}

/** The active ME's first window opened or closed, and full screen on its display or windowed; the show's folder read again. With
 *  keys. The windows are outputs of the installation: only in setup mode, and asked first when one on air goes away. */
function windowButtons({ show, window, actions, subscriptions }: ExtensionContext): void {
  const change = async (of: (state: UiState) => WindowChange) => {
    if (show.state.show.mode !== "setup") return window.showMessage("Output windows: unlock first.");
    const { command, interruption } = of(show.state);
    if (interruption && !(await confirmInterruption(document.body, interruption))) return;
    show.send(command);
  };
  const things = [
    { label: "output window", key: "o", action: "show-menu.outputWindow", setup: true, act: () => void change(toggleWindow) },
    { label: "full screen", key: "f", action: "show-menu.fullscreen", setup: true, act: () => void change(toggleFullScreen) },
    { label: "rescan", key: "s", action: "show-menu.rescan", setup: false, act: () => show.send({ do: "rescan" }) },
  ];
  const buttons = things.map(({ label, action }) => html<HTMLButtonElement>`<button class="menu-pair__button" onclick=${() => actions.run(action)}>${label}</button>`);
  const draw = () => {
    const locked = show.state.show.mode !== "setup";
    things.forEach(({ setup }, k) => (buttons[k].disabled = setup && locked));
  };
  subscriptions.push(
    window.addTo("menu", html`<div class="menu-pair">${buttons}</div>`, 51),
    ...things.map(({ action, act }) => actions.register(action, act)),
    ...things.map(({ key, action }) => actions.registerKey({ key, action, when: () => window.takesShowKeys })),
    show.onDidChange(["show"], draw),
  );
  draw();
}

function log({ show, window, subscriptions }: ExtensionContext): void {
  const view = new LogView();
  const draw = () => view.show(show.state.log);
  subscriptions.push(window.addTo("menu", view.element, 70), show.onDidChange(["log"], draw), window.onDidOpenMenu(() => view.scrollToEnd()));
  draw();
}
