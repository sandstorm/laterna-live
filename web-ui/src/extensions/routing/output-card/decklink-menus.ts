import type { Outputs } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import { SIGNALS, deckLinkText, type DeckLinkSpec } from "../model/outputs/decklink.ts";
import type { RoutingModel } from "../model/routing-model.ts";

/** A DeckLink output's mode and signal. */
export function deckLinkMenus(model: RoutingModel, info: Outputs, { key, spec }: { key: string; spec: DeckLinkSpec }): HTMLElement[] {
  const known = info.devices.find(({ id }) => id === spec.device)?.modes ?? [];
  const modes = known.length ? known : [spec.mode];
  const change = (changed: Partial<DeckLinkSpec>) => model.change(key, { decklink: deckLinkText({ ...spec, ...changed }) });
  return [
    menu(modes.map((mode) => [mode, mode]), spec.mode, (mode) => change({ mode })),
    menu(Object.entries(SIGNALS), spec.signal, (signal) => change({ signal })),
  ];
}

function menu(choices: [value: string, label: string][], chosen: string, choose: (value: string) => void): HTMLElement {
  return html`<select class="routing__select output-card__menu" onchange=${(event: Event) => choose((event.target as HTMLSelectElement).value)}>
    ${choices.map(([value, label]) => html`<option value=${value} selected=${value === chosen}>${label}</option>`)}
  </select>`;
}
