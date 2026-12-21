// The controls with a vertical fader in the SEL strip, as on the APC: a number with a range, and a colour (its hue).
import { html, classes } from "../common.ts";
import type { Scene } from "../generated/index.ts";
import { beatButton } from "./animation.ts";
import { fader, toHex, fromHex, isLight, formatValue, percent } from "./widgets.ts";
import { sendSoon, startEditing, stopEditing, whileEditing } from "./editing.ts";
import { onScene } from "./link.ts";
import { AUDIO, asControl, type Control, type ParamOf, type Send } from "./controls.ts";

/** A ranged number: a vertical fader with the name and the value over it, as on the APC. The intensity (@audio)
 *  shows percent and follows nothing. */
export function faderControl(scene: Scene, param: ParamOf<"float"> & { min: number; max: number }, send: Send): Control {
  const animated = !!scene.controls.animations?.[param.name];
  const isIntensity = param.name === AUDIO;
  const valueText = html`<span class="v"></span>`;
  const show = (value: number) => (valueText.textContent = isIntensity ? percent(value) : formatValue(value));
  /** dragged: shown and sent */
  const moved = (value: number) => {
    show(value);
    send(value);
  };
  /** touched or let go */
  const held = (holding: boolean) => (holding ? startEditing(param.name) : stopEditing());
  const slider = fader(param.min, param.max, param.default as number, moved, held, animated && "off");
  const over = isIntensity ? html`<span class="nobeat">intensity</span>` : beatButton(scene, param);
  const box = html`<div class=${classes("ctrl vert", animated && "animated")} data-name=${param.name}>
    <b title=${param.label}>${param.label}</b>${valueText}${over}${slider}<span class="fn"></span>
  </div>`;
  return asControl(box, (value) => {
    if (typeof value !== "number") return;
    slider.show(value);
    show(value);
  });
}

/** A colour: the fader turns the hue, white at the top, black at the bottom; any other colour: a tap on the
 *  name, which lies on the colour. */
export function colorControl(scene: Scene, param: ParamOf<"color">, send: Send): Control {
  const animated = !!scene.controls.animations?.[param.name];
  let alpha = 1;
  let dragging = false;
  const valueText = html`<span class="v"></span>`;
  /** the colour behind the name and its value, both in what reads best on it */
  const show = (color: number[]) => {
    valueText.textContent = field.value = toHex(color);
    head.style.background = field.value;
    head.classList.toggle("light", isLight(color));
  };
  /** a colour picked in the field: shown and sent */
  const picked = () => {
    show(fromHex(field.value));
    send(fromHex(field.value, alpha));
  };
  /** the hue fader dragged: sent as where it is */
  const turned = (pos: number) => sendSoon(scene.id + "\n" + param.name, onScene(scene.id, { do: "hue", name: param.name, pos }));
  const hue = fader(0, 1, 0, turned, (holding) => (dragging = holding), classes("hue", animated && "off"));
  const field = html<HTMLInputElement>`<input type="color" title="any colour" disabled=${animated} oninput=${picked} ${whileEditing(param.name)}>`;
  const head = html`<label class="chead"><b title=${param.label}>${param.label}</b>${valueText}${field}</label>`;
  const box = html`<div class=${classes("ctrl vert", animated && "animated")} data-name=${param.name}>
    ${head}${beatButton(scene, param)}${hue}<span class="fn"></span>
  </div>`;
  return asControl(box, (value, huePos) => {
    if (!Array.isArray(value)) return;
    alpha = value[3] ?? 1;
    show(value);
    if (!dragging && huePos != null) hue.show(huePos);
  });
}
