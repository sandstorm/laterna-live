import type { ParamOf } from "../../core/params/params.ts";
import { html } from "../dom/dom.ts";
import { controlBox } from "./control-box.ts";
import type { Control, ControlTarget } from "./controls.ts";

/** A switch: on or off. */
export function switchControl(param: ParamOf<"bool">, target: ControlTarget, extras: readonly HTMLElement[]): Control {
  const show = (on: boolean) => {
    button.classList.toggle("toggle--on", on);
    button.setAttribute("aria-pressed", String(on));
    button.textContent = on ? "on" : "off";
  };
  const flip = () => {
    const on = !target.valueOf(param);
    show(on);
    target.set(param, on);
  };
  const button = html`<button class="toggle control__button" onclick=${flip}></button>`;
  return { element: controlBox(param, button, { extras }), param, fader: null, sync: () => show(!!target.valueOf(param)) };
}

/** A choice: a row of buttons, the chosen one marked. */
export function choiceControl(param: ParamOf<"choice">, target: ControlTarget, extras: readonly HTMLElement[]): Control {
  const buttons = param.values.map((value, k) => {
    const choose = () => {
      show(value);
      target.set(param, value);
    };
    return html`<button class="segmented__button" onclick=${choose}>${param.labels[k] ?? String(value)}</button>`;
  });
  const show = (chosen: unknown) => buttons.forEach((button, k) => button.classList.toggle("segmented__button--chosen", param.values[k] === chosen));
  const element = controlBox(param, html`<div class="segmented">${buttons}</div>`, { extras, more: "control--wide" });
  return { element, param, fader: null, sync: () => show(target.valueOf(param)) };
}

/** An event: a button that fires it. */
export function eventControl(param: ParamOf<"event">, target: ControlTarget, extras: readonly HTMLElement[]): Control {
  const button = html`<button class="control__button" onclick=${() => target.set(param, true)}>fire</button>`;
  return { element: controlBox(param, button, { extras }), param, fader: null, sync: () => {} };
}
