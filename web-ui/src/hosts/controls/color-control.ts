import type { ParamOf } from "../../core/params/params.ts";
import { isLight, toHex } from "../../core/values/values.ts";
import { html } from "../dom/dom.ts";
import { Fader } from "../fader/fader.ts";
import { valueText } from "./control-box.ts";
import type { Control, ControlTarget } from "./controls.ts";

/** A colour: the name lies on it, a tap opens the picker; where the target has a hue fader, that turns the hue (white at the
 *  top, black at the bottom). */
export function colorControl(param: ParamOf<"color">, target: ControlTarget, { extras, openPicker }: { extras: readonly HTMLElement[]; openPicker: (anchor: HTMLElement) => void }): Control {
  const text = valueText();
  const head: HTMLElement = html`<button class="control__color opens" title="any colour, and the scene's colours together" onclick=${() => openPicker(head)}>
    <b class="control__name">${param.label}</b>${text}
  </button>`;
  const { hue } = target;
  const fader = hue ? new Fader({ min: 0, max: 1, value: 0, look: "hue", onValue: (position) => hue.turn(param, position), onHold: (held) => target.hold?.(param, held) }) : null;
  const element = html`<div class="control control--vertical" data-param=${param.name}>${head}${extras}${fader?.element ?? null}${fader?.number ?? null}</div>`;
  const sync = () => {
    const color = target.valueOf(param);
    if (!Array.isArray(color)) return;
    text.textContent = head.style.background = toHex(color);
    head.classList.toggle("control__color--light", isLight(color));
    fader?.setDisabled(target.isMoved(param));
    const position = hue?.of(param);
    if (fader && !fader.held && position !== undefined) fader.show(position);
  };
  return { element, param, fader, sync };
}
