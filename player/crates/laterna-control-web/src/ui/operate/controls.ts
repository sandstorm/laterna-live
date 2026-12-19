// A scene's controls in the SEL strip: a fader, a hue fader, a switch, a choice, a point pad, images, text or an event.
// Each is built once (strip.ts builds them again when the scene's controls change) and shows the show's values
// through its `sync`.
import { html, classes } from "../common.ts";
import type { Param, ParamValue, Scene } from "../generated/index.ts";
import { state, message } from "./link.ts";
import { followButton } from "./follow.ts";
import { fader, numberInput, toHex, fromHex, formatValue, percent } from "./widgets.ts";
import { pointControl } from "./pad.ts";
import { imageControl } from "./images.ts";

/** a control; `sync(value, hue)` shows a value from the show (a colour: with where its fader is) */
export type Control = HTMLDivElement & { sync(value: ParamValue | undefined, hue?: number): void };

/** a control of one kind */
export type ParamOf<K extends Param["kind"]> = Extract<Param, { kind: K }>;

/** the control being dragged or typed in (its name): state updates leave it alone */
export let editing: string | null = null;
export function stopEditing(): void {
  editing = null;
}
/** Control `name` is being dragged or typed in. */
export function startEditing(name: string): void {
  editing = name;
}
/** Control `name` is let go (another one may be held by then). */
export function doneEditing(name: string): void {
  if (editing === name) editing = null;
}

/** every scene's first control: how strongly the beat and the sound move it */
export const AUDIO = "@audio";

function ranged(p: Param): p is ParamOf<"float"> & { min: number; max: number } {
  return p.kind === "float" && p.min !== null && p.max !== null && p.max > p.min;
}
/** It has a vertical fader, on the page and on the APC. */
export function hasFader(p: Param): boolean {
  return ranged(p) || p.kind === "color";
}

// values sent at most once a frame per control
const pendingValues = new Map<string, Parameters<typeof message>[0]>();
let sendFrame = 0;
function sendSoon(key: string, m: Parameters<typeof message>[0]): void {
  pendingValues.set(key, m);
  if (sendFrame) return;
  sendFrame = requestAnimationFrame(() => {
    sendFrame = 0;
    for (const pending of pendingValues.values()) message(pending);
    pendingValues.clear();
  });
}
function setParam(id: string, name: string, value: ParamValue): void {
  sendSoon(id + "\n" + name, { param: { id, name, value } });
}

/** Whether scene `id` is on air on any ME: on PGM (or mixing into it) or in a key that is on. */
function onAir(id: string): boolean {
  return (state?.mes ?? []).some((me) => {
    const mixingIn = me.mix != null && me.pvw?.name === id;
    return me.pgm?.name === id || mixingIn || (me.keys ?? []).some((k) => k.src === id && k.level > 0);
  });
}

/** Marks the control as being edited while `input` is touched or focused. */
function holdWhileEditing(input: HTMLElement, name: string): void {
  const done = () => doneEditing(name);
  input.addEventListener("pointerdown", () => startEditing(name));
  input.addEventListener("focus", () => startEditing(name));
  input.addEventListener("pointerup", done);
  input.addEventListener("pointercancel", done);
  input.addEventListener("blur", done);
}

/** what the control is built of: its box, the value text in its head, and how values go out */
export interface Parts {
  box: Control;
  value: HTMLElement;
  send: (v: ParamValue) => void;
}

/** The "♩ beat" button over a fader, red while the value follows something: what and how in the flyout. */
function beatButton(e: Scene, p: Param, follows: boolean): HTMLButtonElement {
  const button = followButton(e, p);
  button.className = classes("fb beatb", follows && "on");
  if (!follows) button.textContent = "♩ beat";
  return button;
}

/** A ranged number: a vertical fader with the name and the value over it, as on the APC. The intensity (@audio)
 *  shows percent and follows nothing. */
function faderControl(e: Scene, p: ParamOf<"float"> & { min: number; max: number }, { box, value, send }: Parts): void {
  const follows = !!e.anims?.[p.name];
  const isIntensity = p.name === AUDIO;
  const show = (v: number) => (value.textContent = isIntensity ? percent(v) : formatValue(v));
  const f = fader(p.min, p.max, p.default as number, (v) => {
    show(v);
    send(v);
  }, (held) => (editing = held ? p.name : null));
  f.classList.toggle("off", follows);
  box.className = classes("ctrl vert", follows && "follows");
  const over = isIntensity ? html`<span class="nobeat">intensity</span>` : beatButton(e, p, follows);
  box.replaceChildren(html`<b title=${p.label}>${p.label}</b>`, value, over, f, html`<span class="fn"></span>`);
  box.sync = (v) => {
    if (typeof v !== "number") return;
    f.show(v);
    show(v);
  };
}

/** A number without a range: a number field, and what it follows. */
function numberControl(e: Scene, p: ParamOf<"float">, { box, value, send }: Parts): void {
  const follows = !!e.anims?.[p.name];
  box.querySelector(".cl")!.append(followButton(e, p));
  box.classList.toggle("follows", follows);
  const input = numberInput(p.min, p.max, p.default as number, (v) => {
    value.textContent = formatValue(v);
    send(v);
  });
  holdWhileEditing(input, p.name);
  input.disabled = follows;
  box.append(input);
  box.sync = (v) => {
    if (typeof v !== "number") return;
    input.value = String(v);
    value.textContent = formatValue(v);
  };
}

/** A switch: on / off. */
function switchControl({ box, send }: Parts): void {
  const button = html<HTMLButtonElement>`<button class="toggle"></button>`;
  button.onclick = () => {
    const on = !button.classList.contains("on");
    box.sync(on);
    send(on);
  };
  box.append(button);
  box.sync = (v) => {
    button.classList.toggle("on", !!v);
    button.textContent = v ? "on" : "off";
  };
}

/** A choice: a row of buttons, the one chosen on. */
function choiceControl(p: ParamOf<"choice">, { box, send }: Parts): void {
  const buttons = p.values.map((v, k) => {
    const choose = () => {
      box.sync(v);
      send(v);
    };
    return html`<button onclick=${choose}>${p.labels[k] ?? String(v)}</button>`;
  });
  box.append(html`<div class="mseg">${buttons}</div>`);
  box.sync = (v) => buttons.forEach((b, k) => b.classList.toggle("on", p.values[k] === v));
}

/** A colour: the fader turns the hue, white at the top, black at the bottom; any other colour: a tap on the field
 *  below it. */
function colorControl(e: Scene, p: ParamOf<"color">, { box, value, send }: Parts): void {
  const follows = !!e.anims?.[p.name];
  let alpha = 1;
  let dragging = false;
  const field = html<HTMLInputElement>`<input type="color" title="any colour">`;
  field.disabled = follows;
  field.oninput = () => {
    value.textContent = field.value;
    send(fromHex(field.value, alpha));
  };
  holdWhileEditing(field, p.name);
  const sendHue = (pos: number) => sendSoon(e.id + "\n" + p.name, { hue: { id: e.id, name: p.name, pos } });
  const f = fader(0, 1, 0, sendHue, (held) => (dragging = held));
  f.classList.add("hue");
  f.classList.toggle("off", follows);
  box.className = classes("ctrl vert", follows && "follows");
  box.replaceChildren(html`<b title=${p.label}>${p.label}</b>`, value, beatButton(e, p, follows), f, html`<span class="fn"></span>`, field);
  box.sync = (v, hue) => {
    if (!Array.isArray(v)) return;
    alpha = v[3] ?? 1;
    field.value = toHex(v);
    value.textContent = field.value;
    if (!dragging && hue != null) f.show(hue);
  };
}

/** Text: live while typing (a lower third on PVW follows each key); on air (PGM, a key on) on Enter / leaving the
 *  field, so half-typed names never go out. */
function textControl(e: Scene, p: ParamOf<"text">, { box, send }: Parts): void {
  const input = html<HTMLInputElement>`<input type="text">`;
  input.oninput = () => {
    if (!onAir(e.id)) send(input.value);
  };
  input.onchange = () => send(input.value);
  holdWhileEditing(input, p.name);
  box.append(input);
  box.sync = (v) => {
    input.value = String(v ?? "");
  };
}

/** An event: a button that fires it. */
function eventControl({ box, send }: Parts): void {
  box.append(html`<button class="fire" onclick=${() => send(true)}>fire</button>`);
}

/** One control of scene `e`, by the kind of its value. */
export function control(e: Scene, p: Param): Control {
  const value = html`<span></span>`;
  const box = html`<div class="ctrl"><div class="cl"><b>${p.label}</b>${value}</div></div>` as Control;
  box.sync = () => {};
  const parts: Parts = { box, value, send: (v) => setParam(e.id, p.name, v) };
  switch (p.kind) {
    case "float":
      value.className = "v";
      if (ranged(p)) faderControl(e, p, parts);
      else numberControl(e, p, parts);
      break;
    case "bool":
      switchControl(parts);
      break;
    case "choice":
      choiceControl(p, parts);
      break;
    case "color":
      value.className = "v";
      colorControl(e, p, parts);
      break;
    case "point":
      pointControl(p, parts);
      break;
    case "image":
      imageControl(e, parts);
      break;
    case "text":
      textControl(e, p, parts);
      break;
    case "event":
      eventControl(parts);
      break;
  }
  return box;
}
