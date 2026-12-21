import { INTENSITY, type RangedParam } from "../../core/params/params.ts";
import { formatValue, percent } from "../../core/values/values.ts";
import { html } from "../dom/dom.ts";
import { Fader } from "../fader/fader.ts";
import { valueText } from "./control-box.ts";
import type { Control, ControlTarget } from "./controls.ts";

/** A number with a range: a vertical fader with the name and the value over it. The intensity shows percent. */
export function faderControl(param: RangedParam, target: ControlTarget, extras: readonly HTMLElement[]): Control {
  const text = valueText();
  const write = (value: number) => (text.textContent = param.name === INTENSITY ? percent(value) : formatValue(value));
  const onValue = (value: number) => {
    write(value);
    target.set(param, value);
  };
  const fader = new Fader({ min: param.min, max: param.max, value: Number(param.default), onValue, onHold: (held) => target.hold?.(param, held) });
  const element = html`<div class="control control--vertical" data-param=${param.name}>
    <b class="control__name" title=${param.label}>${param.label}</b>${text}${extras}${fader.element}${fader.number}
  </div>`;
  const sync = () => {
    fader.setDisabled(target.isMoved(param));
    const value = target.valueOf(param);
    if (fader.held || typeof value !== "number") return;
    fader.show(value);
    write(value);
  };
  return { element, param, fader, sync };
}
