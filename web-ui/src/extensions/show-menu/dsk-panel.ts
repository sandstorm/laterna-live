import type { Dsk } from "../../generated/index.ts";
import { nameOf } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import { html, morphChildren } from "../../hosts/dom/dom.ts";
import { stepper } from "../../hosts/widgets/widgets.ts";
import "./dsk-panel.css";

/** The active ME's DSKs: source, armed or on air, the level, the rate. (The grid's DSK rows switch them.) */
export function dskPanel(show: Show) {
  const element = html`<div></div>`;
  const draw = () => morphChildren(element, show.activeMe.dsks.map((dsk, index) => dskBox(show, dsk, index)));
  return { element, draw };
}

function dskBox(show: Show, dsk: Dsk, index: number): HTMLElement {
  const source = dsk.source ? nameOf(show.state, dsk.source) : "no source";
  return html`<div class="dsk">
    <div class="dsk__title">DSK ${index + 1} · <b class="dsk__source">${source}</b>${status(dsk)}</div>
    <div class="dsk__level"><div class="dsk__level-bar" style=${{ width: `${dsk.level * 100}%` }}></div></div>
    ${stepper(`${dsk.rate.toFixed(2)} s`, { less: () => show.sendToDsk(index, { do: "rateDown" }), more: () => show.sendToDsk(index, { do: "rateUp" }) })}
  </div>`;
}

function status({ level, tie }: Dsk): HTMLElement | null {
  if (level > 0) return html<HTMLElement>`<span class="dsk__status dsk__status--on-air">ON AIR</span>`;
  return tie ? html<HTMLElement>`<span class="dsk__status dsk__status--armed">ARMED</span>` : null;
}
