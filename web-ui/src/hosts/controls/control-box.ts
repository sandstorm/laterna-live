import type { Param } from "../../generated/index.ts";
import { classes, html } from "../dom/dom.ts";

/** Where a control's value is written. */
export function valueText(): HTMLElement {
  return html`<span class="control__value"></span>`;
}

/** A control without a fader: the name and the value in a line (with what is added to it), its input under it. `more`: classes, f.e.
 *  how wide it is. */
export function controlBox(param: Param, input: HTMLElement, { value, extras, more }: { value?: HTMLElement; extras: readonly HTMLElement[]; more?: string }): HTMLElement {
  return html`<div class=${classes("control", more)} data-param=${param.name}>
    <div class="control__head"><b class="control__name">${param.label}</b>${value ?? null}${extras}</div>
    ${input}
  </div>`;
}
