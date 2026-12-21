import type { Outputs, OutputWindow } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { BoardContext } from "../board/board.ts";
import { displayName } from "../model/outputs/names.ts";
import { displayOf, outputKey, type OutputRoute } from "../model/outputs/output.ts";
import { freeDisplays } from "../model/plan/plan.ts";

const FULL_SCREEN = "full";
const WINDOWED = "windowed";

/** Where a window is: its display, full screen or windowed, and for a windowed one whether it stays above the others. */
export function windowMenus({ model, changes }: BoardContext, info: Outputs, route: OutputRoute): HTMLElement[] {
  const window = route.window!;
  const key = outputKey(route);
  const free = freeDisplays([model.applied, model.draft], info, key);
  const change = (changed: Partial<OutputWindow>) => void changes.changeWindow(key, { ...window, ...changed });
  const setFullScreen = (fullScreen: boolean) => {
    const now = displayOf(window);
    // (its display is full: another one)
    change({ fullScreen, display: !fullScreen || free.includes(now) ? window.display : free[0] });
  };
  const mode = html`<select class="routing__select output-card__menu" onchange=${(event: Event) => setFullScreen(valueOf(event) === FULL_SCREEN)}>
    <option value=${FULL_SCREEN} selected=${window.fullScreen} disabled=${!window.fullScreen && !free.length}>Full screen</option>
    <option value=${WINDOWED} selected=${!window.fullScreen}>Windowed</option>
  </select>`;
  return [displayMenu(info, { window, free, choose: (display) => change({ display }) }), mode, ...(window.fullScreen ? [] : [afloatBox(window, change)])];
}

/** The displays to choose from: for a full screen window those that no other fills. One that is not connected now stays to be
 *  seen. */
function displayMenu(info: Outputs, { window, free, choose }: { window: OutputWindow; free: number[]; choose: (display: number) => void }): HTMLElement {
  const now = displayOf(window);
  const possible = window.fullScreen ? free : info.displays.map((_, display) => display);
  const displays = possible.includes(now) ? possible : [...possible, now];
  return html`<select class="routing__select output-card__menu" onchange=${(event: Event) => choose(Number(valueOf(event)))}>
    ${displays.map((display) => html`<option value=${display} selected=${display === now}>${displayName(display, info)}</option>`)}
  </select>`;
}

function afloatBox(window: OutputWindow, change: (changed: Partial<OutputWindow>) => void): HTMLElement {
  const set = (event: Event) => change({ keepAfloat: (event.target as HTMLInputElement).checked });
  return html`<label class="output-card__option" title="above all other windows"><input class="output-card__checkbox" type="checkbox" checked=${window.keepAfloat} onchange=${set}>Keep afloat</label>`;
}

function valueOf(event: Event): string {
  return (event.target as HTMLSelectElement).value;
}
