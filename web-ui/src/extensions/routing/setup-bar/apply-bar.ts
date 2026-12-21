import { html } from "../../../hosts/dom/dom.ts";
import type { CrucialChanges } from "../dialogs/crucial-changes.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import "./apply-bar.css";

/** What is changed but waits, as the show starts again for it: applied (asks first) or discarded. Empty: nothing waits. */
export function applyBar(model: RoutingModel, changes: CrucialChanges): HTMLElement[] {
  const { waiting } = model;
  if (!waiting.length) return [];
  return [
    html`<div class="apply-bar">
    <span class="apply-bar__changes"><b>Not applied yet:</b> ${waiting.join(" · ")}</span>
    <button class="apply-bar__button" onclick=${() => model.discard()}>Discard</button>
    <button class="apply-bar__button apply-bar__button--apply" title="the show starts again; asks first" onclick=${() => void changes.apply()}>Apply…</button>
  </div>`,
  ];
}
