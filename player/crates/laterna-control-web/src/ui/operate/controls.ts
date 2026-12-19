// A scene's controls in the SEL strip: a fader, a hue fader, a switch, a choice, a point pad, images, text or an event.
// Each is built once (strip.ts builds them again when the scene's controls change) and shows the show's values
// through its `sync`.
import { byId, html, classes } from "../common.ts";
import type { Answer, ChoiceParam, FloatParam, Param, ParamValue, PlainParam, PointParam, Scene } from "../types.ts";
import { state, message } from "./link.ts";
import { followButton } from "./follow.ts";
import { fader, numberInput, toHex, fromHex, formatValue, percent } from "./widgets.ts";

/** a control; `sync(value, hue)` shows a value from the show (a colour: with where its fader is) */
export type Control = HTMLDivElement & { sync(value: ParamValue | undefined, hue?: number): void };

/** the control being dragged or typed in (its name): state updates leave it alone */
export let editing: string | null = null;
export function stopEditing(): void {
  editing = null;
}

/** every scene's first control: how strongly the beat and the sound move it */
export const AUDIO = "@audio";

function ranged(p: Param): p is FloatParam & { min: number; max: number } {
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

/** The ME's size (the active one's), or `fallback`. */
function meSize(fallback: [number, number]): [number, number] {
  return state?.mes?.[state.active]?.size ?? fallback;
}

/** A point's range: its own, else 0..1, or 0..the ME's size for one in pixels (an ISF point2D without MIN / MAX). */
function pointRange(p: PointParam): { min: number[]; max: number[] } {
  if (Array.isArray(p.min) && Array.isArray(p.max) && p.max[0] > p.min[0] && p.max[1] > p.min[1]) return { min: p.min, max: p.max };
  const defaults = Array.isArray(p.default) ? p.default : [];
  const inPixels = defaults.some((v) => Math.abs(v) > 1);
  return { min: [0, 0], max: inPixels ? meSize([1920, 1080]) : [1, 1] };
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
  const done = () => {
    if (editing === name) editing = null;
  };
  input.addEventListener("pointerdown", () => (editing = name));
  input.addEventListener("focus", () => (editing = name));
  input.addEventListener("pointerup", done);
  input.addEventListener("pointercancel", done);
  input.addEventListener("blur", done);
}

/** what the control is built of: its box, the value text in its head, and how values go out */
interface Parts {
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
function faderControl(e: Scene, p: FloatParam & { min: number; max: number }, { box, value, send }: Parts): void {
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
function numberControl(e: Scene, p: FloatParam, { box, value, send }: Parts): void {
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
function choiceControl(p: ChoiceParam, { box, send }: Parts): void {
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
function colorControl(e: Scene, p: PlainParam, { box, value, send }: Parts): void {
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

/** A point: a pad in the ME's aspect, x to the right, y up (as in a shader); drag the dot, double-tap for the
 *  default. */
function pointControl(p: PointParam, { box, value, send }: Parts): void {
  const range = pointRange(p);
  const size = meSize([16, 9]);
  const pad = html`<div class="pad" style=${{ aspectRatio: `${size[0]} / ${size[1]}` }}><div class="hx"></div><div class="hy"></div><div class="dot"></div></div>`;
  const [horizontal, vertical, dot] = pad.children as unknown as HTMLElement[];
  let point = [0, 0];
  const fraction = (v: number, k: number) => (v - range.min[k]) / (range.max[k] - range.min[k]);
  const clamp = (x: number) => Math.max(0, Math.min(1, x));
  const show = () => {
    const left = clamp(fraction(point[0], 0)) * 100 + "%";
    const top = (1 - clamp(fraction(point[1], 1))) * 100 + "%";
    dot.style.left = vertical.style.left = left;
    dot.style.top = horizontal.style.top = top;
    value.textContent = point.map(formatValue).join(", ");
  };
  const moveTo = (ev: PointerEvent) => {
    const r = pad.getBoundingClientRect();
    const fx = clamp((ev.clientX - r.left) / r.width);
    const fy = clamp(1 - (ev.clientY - r.top) / r.height);
    point = [range.min[0] + fx * (range.max[0] - range.min[0]), range.min[1] + fy * (range.max[1] - range.min[1])];
    show();
    send(point);
  };
  const done = () => {
    if (editing === p.name) editing = null;
  };
  pad.addEventListener("pointerdown", (ev) => {
    editing = p.name;
    pad.setPointerCapture(ev.pointerId);
    moveTo(ev);
  });
  pad.addEventListener("pointermove", (ev) => {
    if (pad.hasPointerCapture(ev.pointerId)) moveTo(ev);
  });
  pad.addEventListener("pointerup", done);
  pad.addEventListener("pointercancel", done);
  pad.addEventListener("dblclick", () => {
    point = [...(p.default as number[])];
    show();
    send(point);
  });
  box.append(pad);
  box.sync = (v) => {
    if (!Array.isArray(v)) return;
    point = [Number(v[0]) || 0, Number(v[1]) || 0];
    show();
  };
}

/** Uploads an image into the show's images/; its choice, or the error in the hint. */
async function upload(file: File): Promise<string | null> {
  try {
    const response = await fetch(`/api/upload?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
    const answer = (await response.json()) as Answer & { value?: string };
    if (answer.ok) return answer.value ?? null;
    byId("hint").textContent = answer.error ?? "";
  } catch (error) {
    byId("hint").textContent = "upload: " + error;
  }
  return null;
}

/** Images: the scene folder's images and the show's (images/), as thumbnails; an upload goes to the show's
 *  images/. */
function imageControl(e: Scene, { box, value, send }: Parts): void {
  box.classList.add("wide");
  const shortName = (choice: string) => choice.replace(/^show:images\//, "");
  const thumbnail = (choice: string) => `/api/image?id=${encodeURIComponent(e.id)}&f=${encodeURIComponent(choice)}`;
  const buttons = (e.images ?? []).map((choice) => {
    const choose = () => {
      box.sync(choice);
      send(choice);
    };
    return html`<button title=${choice} data-choice=${choice} onclick=${choose}><img loading="lazy" src=${thumbnail(choice)}><span>${shortName(choice)}</span></button>`;
  });
  const picker = html<HTMLLabelElement>`<label>＋ upload<input type="file" accept="image/png,image/jpeg,image/webp"></label>`;
  const file = picker.querySelector("input")!;
  file.onchange = async () => {
    const chosen = file.files?.[0];
    if (!chosen) return;
    picker.firstChild!.textContent = "uploading…";
    const uploaded = await upload(chosen);
    if (uploaded !== null) {
      box.sync(uploaded);
      send(uploaded);
    }
    picker.firstChild!.textContent = "＋ upload";
    file.value = "";
  };
  box.append(html`<div class="imgs">${buttons}${picker}</div>`);
  box.sync = (v) => {
    value.textContent = shortName(String(v ?? ""));
    for (const b of buttons) b.classList.toggle("on", b.dataset.choice === v);
  };
}

/** Text: live while typing (a lower third on PVW follows each key); on air (PGM, a key on) on Enter / leaving the
 *  field, so half-typed names never go out. */
function textControl(e: Scene, p: PlainParam, { box, send }: Parts): void {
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
