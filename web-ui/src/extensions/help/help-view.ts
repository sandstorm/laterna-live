import { classes, html } from "../../hosts/dom/dom.ts";
import { apcDrawing } from "./apc-drawing.ts";
import { devicePage } from "./device-page.ts";
import { APC_MAP } from "./model/apc-map.ts";
import { entriesFor, type SpeedEditorMode } from "./model/speed-editor-map.ts";
import { speedEditorDrawing } from "./speed-editor-drawing.ts";

/** The devices the help has a page for. */
export type HelpDevice = "apc" | "speed-editor";

const TITLES: Record<HelpDevice, string> = { apc: "APC mini mk2", "speed-editor": "Speed Editor" };

/** The help of the controllers: a tab per device; `show` turns to one. */
export interface HelpView {
  readonly element: HTMLElement;
  show(device: HelpDevice): void;
}

/** `wheelTest`: the wheel's measurement, shown on the Speed Editor's page. */
export function helpView(wheelTest: HTMLElement): HelpView {
  const body = html`<div class="help__body"></div>`;
  const tabs = (Object.keys(TITLES) as HelpDevice[]).map((id) => html`<button class="help__tab" data-device=${id} onclick=${() => show(id)}>${TITLES[id]}</button>`);
  const element = html`<div class="help"><header class="help__head">${tabs}</header>${body}</div>`;
  const show = (shown: HelpDevice) => {
    for (const tab of tabs) tab.classList.toggle("help__tab--here", tab.dataset.device === shown);
    body.replaceChildren(shown === "apc" ? apcPage() : speedEditorPage(body, "timeline", wheelTest));
  };
  show("apc");
  return { element, show };
}

function apcPage(): HTMLElement {
  const head = html`<p class="help-page__note">Columns: the scenes of the bank, 1 to 8 (Shift: 9 to 16). It plays the ME lit at the right.</p>`;
  return devicePage({ drawing: apcDrawing(), entries: APC_MAP, head });
}

/** The Speed Editor's page in `mode`; its SOURCE and TIMELINE (the switch and the keys) show the other mode. */
function speedEditorPage(body: HTMLElement, mode: SpeedEditorMode, wheelTest: HTMLElement): HTMLElement {
  const to = (next: SpeedEditorMode) => body.replaceChildren(speedEditorPage(body, next, wheelTest));
  const modes = (["source", "timeline"] as const).map((m) => html`<button class=${classes("help-page__mode", m === mode && "help-page__mode--here")} onclick=${() => to(m)}>${m.toUpperCase()}</button>`);
  const head = html`<div>
    <p class="help-page__note">Timelines screen only. Elsewhere it does nothing. Dim keys: nothing in this mode.</p>
    <div class="help-page__modes">${modes}</div>
    ${wheelTest}
  </div>`;
  const drawing = speedEditorDrawing(mode);
  drawing.addEventListener("click", (event) => {
    const key = (event.target as Element).closest("[data-key]")?.getAttribute("data-key");
    if (key === "SOURCE" || key === "TIMELINE") to(key === "SOURCE" ? "source" : "timeline");
  });
  return devicePage({ drawing, entries: entriesFor(mode), head });
}
