import { html } from "../../hosts/dom/dom.ts";
import type { Extension, ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { dskPanel } from "./dsk-panel.ts";
import { LogView } from "./log-view.ts";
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
  const onTop = html`<button class="toggle" onclick=${() => show.send({ do: "setAlwaysOnTop", on: !show.state.show.alwaysOnTop })}>multiview on top</button>`;
  const draw = () => {
    const { editor, scenes, editorReload, alwaysOnTop, windowMode } = show.state.show;
    reload.hidden = !editor && scenes.every((scene) => scene.kind === "cables");
    reload.classList.toggle("toggle--on", editorReload === "program");
    onTop.hidden = windowMode === "headless";
    onTop.classList.toggle("toggle--on", alwaysOnTop);
  };
  subscriptions.push(window.addTo("menu", reload, 50), window.addTo("menu", onTop, 50), show.onDidChange(["show"], draw));
  draw();
}

/** The active ME's output window opened or hidden, and fullscreen on its display; the show's folder read again. With keys. */
function windowButtons({ show, window, actions, subscriptions }: ExtensionContext): void {
  const things = [
    { label: "output window", key: "o", action: "show-menu.outputWindow", act: () => show.send({ do: "showWindow", me: show.state.show.activeMe, open: !show.activeMe.windowOpen, display: null }) },
    { label: "fullscreen", key: "f", action: "show-menu.fullscreen", act: () => show.send({ do: "fullscreen", me: show.state.show.activeMe }) },
    { label: "rescan", key: "s", action: "show-menu.rescan", act: () => show.send({ do: "rescan" }) },
  ];
  const buttons = things.map(({ label, action }) => html`<button class="menu-pair__button" onclick=${() => actions.run(action)}>${label}</button>`);
  subscriptions.push(
    window.addTo("menu", html`<div class="menu-pair">${buttons}</div>`, 51),
    ...things.map(({ action, act }) => actions.register(action, act)),
    ...things.map(({ key, action }) => actions.registerKey({ key, action, when: () => window.takesShowKeys })),
  );
}

function log({ show, window, subscriptions }: ExtensionContext): void {
  const view = new LogView();
  const draw = () => view.show(show.state.log);
  subscriptions.push(window.addTo("menu", view.element, 70), show.onDidChange(["log"], draw), window.onDidOpenMenu(() => view.scrollToEnd()));
  draw();
}
