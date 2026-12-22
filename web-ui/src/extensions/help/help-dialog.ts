import { openDialog } from "../../hosts/dialog/dialog.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import { apcDrawing } from "./apc-drawing.ts";
import { devicePage } from "./device-page.ts";
import { APC_MAP } from "./model/apc-map.ts";
import { entriesFor, type SpeedEditorMode } from "./model/speed-editor-map.ts";
import { speedEditorDrawing } from "./speed-editor-drawing.ts";

/** The devices the help has a page for. */
export type HelpDevice = "apc" | "speed-editor";

const TITLES: Record<HelpDevice, string> = { apc: "APC mini mk2", "speed-editor": "Speed Editor" };

/** The help over the page, open on `device`; its tabs switch to the other. */
export function openHelp(device: HelpDevice): void {
  const body = html`<div class="help__body"></div>`;
  const tabs = (Object.keys(TITLES) as HelpDevice[]).map((id) => html`<button class="help__tab" data-device=${id} onclick=${() => show(id)}>${TITLES[id]}</button>`);
  const dialog = openDialog(document.body, html`<div class="help">
    <header class="help__head">${tabs}<span class="help__space"></span><button class="help__done" autofocus onclick=${() => dialog.close()}>Done</button></header>
    ${body}
  </div>`, "help-dialog");
  const show = (shown: HelpDevice) => {
    for (const tab of tabs) tab.classList.toggle("help__tab--here", tab.dataset.device === shown);
    body.replaceChildren(shown === "apc" ? apcPage() : speedEditorPage(body, "timeline"));
  };
  show(device);
}

function apcPage(): HTMLElement {
  const head = html`<p class="help-page__note">Columns: the scenes of the bank, 1 to 8 (Shift: 9 to 16). It plays the ME lit at the right.</p>`;
  return devicePage({ drawing: apcDrawing(), entries: APC_MAP, head });
}

/** The Speed Editor's page in `mode`; its SOURCE and TIMELINE (the switch and the keys) show the other mode. */
function speedEditorPage(body: HTMLElement, mode: SpeedEditorMode): HTMLElement {
  const to = (next: SpeedEditorMode) => body.replaceChildren(speedEditorPage(body, next));
  const modes = (["source", "timeline"] as const).map((m) => html`<button class=${classes("help-page__mode", m === mode && "help-page__mode--here")} onclick=${() => to(m)}>${m.toUpperCase()}</button>`);
  const head = html`<div>
    <p class="help-page__note">Timelines screen only. Elsewhere it does nothing. Dim keys: nothing in this mode.</p>
    <div class="help-page__modes">${modes}</div>
  </div>`;
  const drawing = speedEditorDrawing(mode);
  drawing.addEventListener("click", (event) => {
    const key = (event.target as Element).closest("[data-key]")?.getAttribute("data-key");
    if (key === "SOURCE" || key === "TIMELINE") to(key === "SOURCE" ? "source" : "timeline");
  });
  return devicePage({ drawing, entries: entriesFor(mode), head });
}
