import type { Param, ParamValue } from "../../generated/index.ts";
import type { ParamOf } from "../../core/params/params.ts";
import { formatValue } from "../../core/values/values.ts";
import { html } from "../dom/dom.ts";
import { controlBox, valueText } from "./control-box.ts";
import type { Control, ControlTarget } from "./controls.ts";

/** A number without a range: a number field. */
export function numberControl(param: ParamOf<"float">, target: ControlTarget, extras: readonly HTMLElement[]): Control {
  const text = valueText();
  text.classList.add("control__value--at-end");
  const typed = () => {
    const value = parseFloat(input.value);
    if (!Number.isFinite(value)) return;
    text.textContent = formatValue(value);
    target.set(param, value);
  };
  const input = html<HTMLInputElement>`<input class="field" type="number" step="any" oninput=${typed} ${whileHeld(param, target)}>`;
  const sync = () => {
    input.disabled = target.isMoved(param);
    const value = target.valueOf(param);
    if (isTypedIn(input) || typeof value !== "number") return;
    input.value = String(value);
    text.textContent = formatValue(value);
  };
  return { element: controlBox(param, input, { value: text, extras }), param, fader: null, sync };
}

/** Text: live while typing (a lower third on PVW follows each key), or with Enter where half-typed names would be on air. */
export function textControl(param: ParamOf<"text">, target: ControlTarget, extras: readonly HTMLElement[]): Control {
  const send = () => target.set(param, input.value);
  const typed = () => {
    if (!target.waitsForEnter?.()) send();
  };
  const input = html<HTMLInputElement>`<input class="field" type="text" oninput=${typed} onchange=${send} ${whileHeld(param, target)}>`;
  const sync = () => {
    const value: ParamValue = target.valueOf(param);
    input.disabled = target.isMoved(param);
    if (!isTypedIn(input)) input.value = String(value ?? "");
  };
  return { element: controlBox(param, input, { extras, more: "control--wide" }), param, fader: null, sync };
}

/** Typing is one change, from entering the field to leaving it. */
function whileHeld(param: Param, target: ControlTarget) {
  return { onfocus: () => target.hold?.(param, true), onblur: () => target.hold?.(param, false) };
}

function isTypedIn(input: HTMLInputElement): boolean {
  return document.activeElement === input;
}
