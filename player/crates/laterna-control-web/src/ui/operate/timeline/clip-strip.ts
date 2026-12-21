// The selected clip in the strip: every value of its scene at the playhead, with ‹ ◆ › to go to its keyframes and set or
// remove one, ↺ back to the preset; and the timeline's presets of the scene (tap: the clip follows it, hold: store).
import { byId, classes, html } from "../../common.ts";
import type { Clip, Param, ParamValue, Scene, TrackTarget } from "../../generated/index.ts";
import { currentState } from "../link.ts";
import { nameOf } from "../arrangement.ts";
import { asControl, choiceControl, ranged, switchControl, type Control } from "../controls.ts";
import { imageControl } from "../images.ts";
import { pointControl } from "../pad.ts";
import { fader, formatValue, fromHex, toHex } from "../widgets.ts";
import { ui } from "../ui.ts";
import { begin, change, during, editable, end, timeline } from "./content.ts";
import { clipsOn, findClip, followingPreset, keyframeAt, keyframesOf, presetOf, sets, storingPreset, valueOf, withClip, withKeyframe, withoutKeyframe, withValue } from "./model.ts";
import { targetName } from "./tracks.ts";
import { command, positionOf } from "./transport.ts";

const PRESET_SLOTS = 14;
/** how long a slot is held to store (ms) */
const HOLD_MS = 600;

/** The playhead, in seconds after the clip's start; beside the clip: at its nearer end. */
function atPlayhead(clip: Clip): { at: number; inside: boolean } {
  const at = positionOf(ui.timeline!) - clip.start;
  return { at: Math.min(clip.length, Math.max(0, at)), inside: at >= -0.01 && at <= clip.length + 0.01 };
}

/** Changes the clip `id`, as one step to undo. */
function changeClip(id: number, how: (clip: Clip) => Clip): void {
  change((now) => {
    const found = findClip(now, id);
    return found ? withClip(now, found.target, how(found.clip)) : now;
  });
}

/** The control in hand: where the clip was when it was touched, so that a movement while the time goes on stays one value. */
let held: { name: string; at: number } | null = null;
/** the slot being held stored: its click recalls nothing */
let stored = false;

/** `value` for the clip while its control is held, or at once. */
function setValue(id: number, name: string, value: ParamValue): void {
  const clip = findClip(timeline()!, id)?.clip;
  if (!clip) return;
  const { at, inside } = atPlayhead(clip);
  // (a value that moves has its keyframes in the clip: beside it there is none to change)
  if (keyframesOf(clip, name).length && !inside && !held) return;
  if (!held) return changeClip(id, (now) => withValue(now, name, at, value));
  const now = begin();
  const found = now && findClip(now, id);
  if (found) during(withClip(now, found.target, withValue(found.clip, name, held.at, value)));
}

function hold(id: number, name: string, on: boolean): void {
  const clip = timeline() && findClip(timeline()!, id)?.clip;
  if (on && !held && clip && begin()) held = { name, at: atPlayhead(clip).at };
  if (on || !held) return;
  held = null;
  end();
}

/** To the next keyframe of the value (`by` 1) or the one before (-1), in this clip or another one of the scene on its track. */
function toKeyframe(id: number, name: string, by: 1 | -1): void {
  const found = findClip(timeline()!, id);
  if (!found) return;
  const now = positionOf(ui.timeline!);
  const all = clipsOn(timeline()!, found.target)
    .filter((clip) => clip.scene === found.clip.scene)
    .flatMap((clip) => keyframesOf(clip, name).filter((keyframe) => keyframe.at >= -0.01 && keyframe.at <= clip.length).map((keyframe) => ({ clip: clip.id, at: clip.start + keyframe.at })));
  const next = all.filter(({ at }) => (at - now) * by > 0.03).sort((a, b) => (a.at - b.at) * by)[0];
  if (!next) return;
  ui.clip = next.clip;
  command(ui.timeline!, { do: "seek", at: next.at });
}

/** The value's control alone: a fader, a colour, … */
function input(scene: Scene, param: Param, id: number): Control {
  const send = (value: ParamValue) => setValue(id, param.name, value);
  const holding = (on: boolean) => hold(id, param.name, on);
  const text = html`<span class="v"></span>`;
  const label = html`<b title=${param.label}>${param.label}</b>`;
  if (ranged(param)) {
    const slider = fader(param.min, param.max, param.default as number, send, holding);
    const box = html`<div class="ctrl vert">${label}${text}${slider}</div>`;
    return asControl(box, (value) => {
      if (typeof value !== "number") return;
      slider.show(value);
      text.textContent = formatValue(value);
    });
  }
  switch (param.kind) {
    case "bool":
      return switchControl(param, send);
    case "choice":
      return choiceControl(param, send);
    case "point":
      return pointControl(param, send);
    case "image":
      return imageControl(scene, param, send);
    case "color": {
      let alpha = 1;
      const field = html<HTMLInputElement>`<input class="clip-strip__color" type="color" oninput=${() => (holding(true), send(fromHex(field.value, alpha)))} onchange=${() => holding(false)}>`;
      const box = html`<div class="ctrl vert">${label}${text}${field}</div>`;
      return asControl(box, (value) => {
        if (!Array.isArray(value)) return;
        alpha = value[3] ?? 1;
        field.value = text.textContent = toHex(value);
      });
    }
    default: {
      const number = param.kind === "float";
      const entered = () => (number ? Number.isFinite(parseFloat(field.value)) && send(parseFloat(field.value)) : send(field.value));
      const field = html<HTMLInputElement>`<input type=${number ? "number" : "text"} step="any" onchange=${entered}>`;
      const box = html`<div class=${classes("ctrl other", number ? "float" : "text")}><div class="cl">${label}</div>${field}</div>`;
      return asControl(box, (value) => {
        if (document.activeElement !== field) field.value = String(value ?? "");
      });
    }
  }
}

/** A value's control with its keyframe buttons. */
function valueControl(scene: Scene, param: Param, id: number): HTMLElement {
  const control = input(scene, param, id);
  control.dataset.name = param.name;
  const setOrRemove = () =>
    changeClip(id, (clip) => {
      const { at, inside } = atPlayhead(clip);
      if (!inside) return clip;
      if (keyframeAt(clip, param.name, at)) return withoutKeyframe(clip, param.name, at);
      return withKeyframe(clip, param.name, at, valueOf(timeline()!, clip, param, at));
    });
  control.append(html`<div class="keyframe-nav">
    <button class="keyframe-nav__button" title="the keyframe before" aria-label=${`${param.label}: keyframe before`} onclick=${() => toKeyframe(id, param.name, -1)}>‹</button>
    <button class="keyframe-nav__button" data-keyframe="here" title="a keyframe at the playhead: set, or removed" aria-label=${`${param.label}: keyframe here`} onclick=${setOrRemove}><i class="keyframe-nav__diamond"></i></button>
    <button class="keyframe-nav__button" title="the next keyframe" aria-label=${`${param.label}: next keyframe`} onclick=${() => toKeyframe(id, param.name, 1)}>›</button>
    <button class="keyframe-nav__button" data-keyframe="reset" title="back to the preset" aria-label=${`${param.label}: back to the preset`} onclick=${() => changeClip(id, (clip) => followingPreset(clip, param.name))}>↺</button>
  </div>`);
  return control;
}

function slot(scene: Scene, params: Param[], id: number, k: number): HTMLElement {
  let holding: ReturnType<typeof setTimeout> | undefined;
  const store = () => {
    stored = true;
    button.classList.remove("holding");
    change((now) => {
      const clip = findClip(now, id)?.clip;
      return clip ? storingPreset(now, id, k, params, atPlayhead(clip).at) : now;
    });
  };
  const press = () => {
    stored = false;
    if (!editable()) return;
    button.classList.add("holding");
    holding = setTimeout(store, HOLD_MS);
  };
  const letGo = () => {
    clearTimeout(holding);
    button.classList.remove("holding");
  };
  const follow = () => {
    const justStored = stored;
    stored = false;
    if (justStored || !timeline()?.presets[scene.id]?.[k]) return;
    changeClip(id, (clip) => ({ ...clip, preset: k, values: {} }));
  };
  const button = html`<button data-slot=${k} title="tap: the clip follows it · hold: store" onclick=${follow} onpointerdown=${press} onpointerup=${letGo} onpointerleave=${letGo} onpointercancel=${letGo} oncontextmenu=${(ev: Event) => ev.preventDefault()}>${k}</button>`;
  return button;
}

function build(box: HTMLElement, scene: Scene, clip: Clip, target: TrackTarget): void {
  const params = scene.params.filter((param) => param.kind !== "event");
  const values = params.map((param) => valueControl(scene, param, clip.id));
  const says = params.length ? null : html`<p class="dim">${scene.paramsKnown ? "This scene has nothing to set." : "Its controls show here once it has run (cue it in Live, or play the timeline over it)."}</p>`;
  box.replaceChildren(
    html`<div class="shead">
      <div class="sname"><div class="sline"><b>${nameOf(scene.id)}</b><span class="skind">clip on ${targetName(target)}</span></div></div>
      <div class="slots clip-strip__presets">${Array.from({ length: PRESET_SLOTS }, (_, i) => slot(scene, params, clip.id, i + 1))}</div>
    </div>`,
    html`<div class="faders clip-strip__values">${values}</div>`,
  );
  if (says) box.append(says);
}

let builtFrom = "";
export function renderClipStrip(): void {
  const box = byId("tlstrip");
  const now = timeline();
  const found = now && findClip(now, ui.clip);
  if (!now || !found) {
    builtFrom = "";
    const says = now ? "Click a clip to set its values here. Add one with + in a track, or drag a scene into one." : "";
    if (box.textContent !== says) box.replaceChildren(html`<p class="dim">${says}</p>`);
    return;
  }
  const { clip, target } = found;
  const scene = currentState().scenes.find((other) => other.id === clip.scene);
  if (!scene) {
    builtFrom = "";
    return box.replaceChildren(html`<p class="dim">${clip.scene} is not in the show any more.</p>`);
  }
  const from = JSON.stringify([ui.timeline, clip.id, target, scene.id, scene.params, scene.paramsKnown, scene.images ?? null, nameOf(scene.id)]);
  if (from !== builtFrom && !held) {
    builtFrom = from;
    build(box, scene, clip, target);
  }
  box.classList.toggle("clip-strip--locked", !editable());
  const { at, inside } = atPlayhead(clip);
  for (const control of box.querySelectorAll<Control>(".ctrl")) {
    const param = scene.params.find((other) => other.name === control.dataset.name);
    if (!param) continue;
    const keyed = keyframesOf(clip, param.name).length > 0;
    const heldHere = held?.name === param.name;
    // (while a fader is held its value is the clip's where it was touched)
    control.sync(valueOf(now, clip, param, heldHere ? held!.at : at));
    control.classList.toggle("clip-strip__value--own", sets(clip, param.name));
    control.querySelector(".vf")?.classList.toggle("off", keyed && !inside && !heldHere);
    const diamond = control.querySelector<HTMLButtonElement>('[data-keyframe="here"]')!;
    diamond.classList.toggle("keyframe-nav__button--keyed", keyed);
    diamond.classList.toggle("keyframe-nav__button--here", !!keyframeAt(clip, param.name, at));
    diamond.disabled = !inside;
    control.querySelector<HTMLButtonElement>('[data-keyframe="reset"]')!.disabled = !sets(clip, param.name);
  }
  const slots = now.presets[scene.id] ?? {};
  for (const button of box.querySelectorAll<HTMLElement>("[data-slot]")) {
    const k = Number(button.dataset.slot);
    button.classList.toggle("full", !!slots[k]);
    button.classList.toggle("clip-strip__preset--followed", clip.preset === k && !!presetOf(now, clip));
  }
}
