import { classes, html } from "../../../hosts/dom/dom.ts";
import { fillTrack } from "../../../hosts/widgets/widgets.ts";
import { Gesture } from "../gesture.ts";
import { outputKey, type OutputRoute } from "../model/outputs/output.ts";
import type { RoutingModel } from "../model/routing-model.ts";

/** Below this an output is darker than it could be. */
const FULL = 0.995;

/** An output's brightness (after the ME's), in effect while it is dragged. */
export function trimControl(model: RoutingModel, route: OutputRoute): HTMLElement {
  const key = outputKey(route);
  const trim = route.trim ?? 1;
  const gesture = new Gesture(() => model.endAdjust());
  // (found through the event: a card drawn again keeps the slider that is on the page, not this one)
  const drag = (event: Event) => {
    const slider = event.currentTarget as HTMLInputElement;
    const brightness = Number(slider.value);
    fillTrack(slider);
    slider.nextElementSibling!.textContent = shown(brightness);
    slider.parentElement!.classList.toggle("trim--low", brightness < FULL);
    gesture.began();
    model.adjust(key, { trim: brightness });
  };
  const slider = html<HTMLInputElement>`<input class="trim__slider" type="range" min="0" max="1" step="0.01" value=${trim} oninput=${drag} onchange=${gesture.ended} onpointercancel=${gesture.ended}>`;
  fillTrack(slider);
  return html`<label class=${classes("trim", trim < FULL && "trim--low")}>brightness${slider}<b class="trim__value">${shown(trim)}</b></label>`;
}

function shown(brightness: number): string {
  return `${Math.round(brightness * 100)}%`;
}
