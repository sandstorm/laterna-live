// A scene's controls in the SEL strip: a fader, a hue fader, a switch, a choice, a point pad, images, text or an event.
// Each is built once (strip.ts builds them again when the scene's controls change) and shows the show's values
// through its `sync`.
import { html, classes } from "../common.ts";
import type { Param, ParamValue, Scene } from "../generated/index.ts";
import { state } from "./link.ts";
import { animationButton } from "./animation.ts";
import { formatValue } from "./widgets.ts";
import { setParam, whileEditing } from "./editing.ts";
import { colorControl, faderControl } from "./faders.ts";
import { pointControl } from "./pad.ts";
import { imageControl } from "./images.ts";

/** a control; `sync(value, hue)` shows a value from the show (a colour: with where its fader is) */
export type Control = HTMLDivElement & { sync(value: ParamValue | undefined, hue?: number): void };
/** a control of one kind */
export type ParamOf<K extends Param["kind"]> = Extract<Param, { kind: K }>;
/** sends a control's value to the show */
export type Send = (value: ParamValue) => void;

/** every scene's first control: how strongly the beat and the sound move it */
export const AUDIO = "@audio";

/** A number with a range: it gets a fader. */
export function ranged(p: Param): p is ParamOf<"float"> & { min: number; max: number } {
  return p.kind === "float" && p.min !== null && p.max !== null && p.max > p.min;
}
/** It has a vertical fader, on the page and on the APC. */
export function hasFader(p: Param): boolean {
  return ranged(p) || p.kind === "color";
}

/** `box` as a control that shows the show's values with `sync`. */
export function asControl(box: HTMLElement, sync: Control["sync"]): Control {
  return Object.assign(box, { sync }) as Control;
}

/** Whether scene `id` is on air on any ME: on PGM (or mixing into it) or in a DSK that is on. */
function onAir(id: string): boolean {
  return (state?.mes ?? []).some((me) => {
    const mixingIn = me.transitionPosition != null && me.preview?.scene === id;
    return me.program?.scene === id || mixingIn || (me.dsks ?? []).some((dsk) => dsk.source === id && dsk.level > 0);
  });
}

/** A number without a range: a number field, and what it follows. */
function numberControl(scene: Scene, param: ParamOf<"float">, send: Send): Control {
  const animated = !!scene.controls.animations?.[param.name];
  const valueText = html`<span class="v"></span>`;
  /** a number typed: shown and sent */
  const typed = (ev: Event) => {
    const value = parseFloat((ev.target as HTMLInputElement).value);
    if (!Number.isFinite(value)) return;
    valueText.textContent = formatValue(value);
    send(value);
  };
  const input = html<HTMLInputElement>`<input type="number" step="any" value=${param.default as number} disabled=${animated} oninput=${typed} ${whileEditing(param.name)}>`;
  const box = html`<div class=${classes("ctrl", animated && "animated", "other float")} data-name=${param.name}>
    <div class="cl"><b>${param.label}</b>${valueText}${animationButton(scene, param)}</div>
    ${input}
  </div>`;
  return asControl(box, (value) => {
    if (typeof value !== "number") return;
    input.value = String(value);
    valueText.textContent = formatValue(value);
  });
}

/** A switch: on / off. */
export function switchControl(param: ParamOf<"bool">, send: Send): Control {
  /** the other way than it is now: shown and sent */
  const flip = () => {
    const on = !button.classList.contains("on");
    control.sync(on);
    send(on);
  };
  const button = html`<button class="toggle" onclick=${flip}></button>`;
  const box = html`<div class="ctrl other bool" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b><span></span></div>
    ${button}
  </div>`;
  const control = asControl(box, (value) => {
    button.classList.toggle("on", !!value);
    button.textContent = value ? "on" : "off";
  });
  return control;
}

/** A choice: a row of buttons, the one chosen on. */
export function choiceControl(param: ParamOf<"choice">, send: Send): Control {
  const buttons = param.values.map((value, k) => {
    /** this one chosen: shown and sent */
    const choose = () => {
      control.sync(value);
      send(value);
    };
    return html`<button onclick=${choose}>${param.labels[k] ?? String(value)}</button>`;
  });
  const box = html`<div class="ctrl other choice" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b><span></span></div>
    <div class="mseg">${buttons}</div>
  </div>`;
  const control = asControl(box, (chosen) => buttons.forEach((b, k) => b.classList.toggle("on", param.values[k] === chosen)));
  return control;
}

/** Text: live while typing (a lower third on PVW follows each key); on air (PGM, a key on) on Enter / leaving the
 *  field, so half-typed names never go out. */
function textControl(scene: Scene, param: ParamOf<"text">, send: Send): Control {
  /** a key typed: sent unless the scene is on air */
  const typed = () => {
    if (!onAir(scene.id)) send(input.value);
  };
  /** Enter or the field left: sent */
  const entered = () => send(input.value);
  const input = html<HTMLInputElement>`<input type="text" oninput=${typed} onchange=${entered} ${whileEditing(param.name)}>`;
  const box = html`<div class="ctrl other text" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b><span></span></div>
    ${input}
  </div>`;
  return asControl(box, (value) => {
    input.value = String(value ?? "");
  });
}

/** An event: a button that fires it. */
function eventControl(param: ParamOf<"event">, send: Send): Control {
  /** fires the event */
  const fire = () => send(true);
  const box = html`<div class="ctrl other event" data-name=${param.name}>
    <div class="cl"><b>${param.label}</b><span></span></div>
    <button class="fire" onclick=${fire}>fire</button>
  </div>`;
  return asControl(box, () => {});
}

/** One control of scene `scene`, by the kind of its value. */
export function control(scene: Scene, param: Param): Control {
  const send: Send = (value) => setParam(scene.id, param.name, value);
  switch (param.kind) {
    case "float":
      return ranged(param) ? faderControl(scene, param, send) : numberControl(scene, param, send);
    case "bool":
      return switchControl(param, send);
    case "choice":
      return choiceControl(param, send);
    case "color":
      return colorControl(scene, param);
    case "point":
      return pointControl(param, send);
    case "image":
      return imageControl(scene, param, send);
    case "text":
      return textControl(scene, param, send);
    case "event":
      return eventControl(param, send);
  }
}
