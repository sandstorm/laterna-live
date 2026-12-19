// SEL: the selected scene's controls (values live wherever it runs, saved per scene; 14 preset slots: tap recalls,
// hold stores; reset; 🎲 picks new floats, colours and points within their ranges). Built again when the scene or its
// controls change; the values are synced into it with every state.
import { byId, html } from "../common.ts";
import type { Scene, UiState } from "../generated/index.ts";
import { onScene, redraw, send } from "./link.ts";
import { arrangement, nameOf, restartOf } from "./arrangement.ts";
import { lookOf } from "./looks.ts";
import { control, hasFader, AUDIO, type Control } from "./controls.ts";
import { editing, stopEditing } from "./editing.ts";
import { settings, settingsOpen } from "./settings.ts";
import { animationText } from "./animation.ts";
import { costText } from "./health.ts";
import { closeFlyout } from "./flyout.ts";

const PRESET_SLOTS = 14;
/** how long a preset slot is held to store */
const HOLD_MS = 600;

function remembered(): string | null {
  try {
    return localStorage.getItem("cn-sel");
  } catch {
    return null;
  }
}

/** the selected scene (SEL): this page's, the show's as soon as it says */
export let selected: string | null = remembered();
/** what the strip was built from (built again when it changes) */
let builtFrom = "";
/** the SEL the show has, as far as this page knows (undefined: no state yet) */
let showsSel: string | null | undefined;
let selSentAt = 0;

/** Selects scene `id` (null: none), here and for the show (the SEL is shared with any other control surface). */
export function select(id: string | null): void {
  showsSel = id;
  selSentAt = Date.now();
  send({ do: "select", scene: id });
  keepSelected(id);
  redraw();
}

/** Takes over the show's SEL from a state; the page's own pick goes there first if the show has none. */
export function syncSelected(s: UiState): void {
  const now = s.selected ?? null;
  if (showsSel === undefined) {
    showsSel = now;
    if (now === null && selected) {
      showsSel = selected;
      send({ do: "select", scene: selected });
    } else if (now !== selected) keepSelected(now);
    return;
  }
  // ours on its way
  if (now === showsSel || Date.now() - selSentAt < 500) return;
  showsSel = now;
  keepSelected(now);
}

function keepSelected(id: string | null): void {
  selected = id;
  try {
    if (id) localStorage.setItem("cn-sel", id);
    else localStorage.removeItem("cn-sel");
  } catch {}
  builtFrom = "";
}

/** A preset slot: tap recalls, holding 0.6 s stores the current values. */
function presetSlot(scene: Scene, slot: number): HTMLButtonElement {
  let holdTimer: ReturnType<typeof setTimeout> | null = null;
  let stored = false;
  const stopHolding = () => {
    if (holdTimer !== null) clearTimeout(holdTimer);
    holdTimer = null;
    button.classList.remove("holding");
  };
  /** held long enough: the values stored into the slot */
  const store = () => {
    stopHolding();
    stored = true;
    send(onScene(scene.id, { do: "storePreset", slot }));
    button.classList.add("flash");
    setTimeout(() => button.classList.remove("flash"), 300);
  };
  /** touched: held until it stores */
  const press = (ev: PointerEvent) => {
    ev.preventDefault();
    stored = false;
    button.classList.add("holding");
    holdTimer = setTimeout(store, HOLD_MS);
  };
  /** let go before it stored: recalls */
  const release = () => {
    const wasHeld = holdTimer !== null;
    stopHolding();
    if (wasHeld && !stored) send(onScene(scene.id, { do: "recallPreset", slot }));
  };
  /** no menu on a long press */
  const noMenu = (ev: Event) => ev.preventDefault();
  const button = html<HTMLButtonElement>`<button class="slot" title="tap: recall · hold: store" onpointerdown=${press} onpointerup=${release} onpointerleave=${stopHolding} onpointercancel=${stopHolding} oncontextmenu=${noMenu}>${slot}</button>`;
  return button;
}

/** The strip's head: the name with the kind and cost, the settings; the presets, 🎲 and reset; edit ↗ and ✕. */
function stripHead(scene: Scene): HTMLElement {
  /** new values for the floats, colours and points */
  const randomize = () => send(onScene(scene.id, { do: "randomize" }));
  /** the patch's own values */
  const reset = () => send(onScene(scene.id, { do: "reset" }));
  /** nothing selected */
  const close = () => select(null);
  const slots: HTMLElement[] = [];
  for (let k = 1; k <= PRESET_SLOTS; k++) {
    slots.push(presetSlot(scene, k));
    if (k === 7) slots.push(html`<button class="rnd" title="new floats, colours and points within their ranges" onclick=${randomize}>🎲</button>`);
  }
  return html`<div class="shead">
    <div class="sname">
      <div class="sline"><b>${nameOf(scene.id)}</b><span class="skind">${scene.kind}</span><span class="scost"></span></div>
      ${settings(scene, false)}
    </div>
    <div class="slots">${slots}<button class="reset" title="the patch's own values, nothing follows the beat" onclick=${reset}>reset</button></div>
    ${scene.edit ? html`<a class="sbtn" href=${scene.edit} target="_blank">edit ↗</a>` : null}
    <button class="sbtn" onclick=${close}>✕</button>
    ${settingsOpen ? settings(scene, true) : null}
  </div>`;
}

/** What the strip says when the scene has no controls. */
function noControls(scene: Scene): string {
  if (scene.kind !== "cables") return "No controls.";
  if (!scene.paramsKnown) return "Its variables show here once it has loaded (cue it).";
  return "No controls: this patch has no variables. Add them in the editor (Ops.Vars.VarSetNumber / Bool / String) and read them where needed.";
}

/** Builds the strip of `scene`: the head, then all controls side by side: the faders in the scene's order, as on
 *  the APC, then the others. */
function buildStrip(box: HTMLElement, scene: Scene): void {
  stopEditing();
  const params = scene.params ?? [];
  const faders = params.filter(hasFader).map((param) => control(scene, param));
  const others = params.filter((param) => !hasFader(param)).map((param) => control(scene, param));
  const empty = !params.some((param) => param.name !== AUDIO);
  box.replaceChildren(stripHead(scene), html`<div class="faders">${faders}${others}</div>`);
  if (empty) box.append(html`<p class="dim">${noControls(scene)}</p>`);
}

/** What the strip is built from: the scene, its controls and what they follow, its settings. (Of what a value
 *  follows only its button shows something: not built again while the ends are dragged.) */
function builtFromOf(s: UiState, scene: Scene): string {
  const animations = (scene.params ?? []).map((param) => animationText(scene.controls.animations?.[param.name]));
  const own = [scene.id, lookOf(scene), settingsOpen, restartOf(scene), arrangement().buttons, s.activeMe];
  const controls = [scene.params, scene.paramsKnown, scene.images ?? null, s.mes[s.activeMe]?.size ?? ""];
  return JSON.stringify([animations, own, controls]);
}

/** The SEL strip for the selected scene: built when it changed, its values and presets synced with every state. */
export function renderStrip(s: UiState): void {
  const box = byId("strip");
  const scene = s.scenes.find((x) => x.id === selected);
  for (const b of byId("grid").querySelectorAll<HTMLElement>(".selb")) b.classList.toggle("on", b.dataset.sel === selected);
  if (!scene) {
    box.hidden = true;
    builtFrom = "";
    if (!byId("flyanimation").hidden) closeFlyout();
    return;
  }
  box.hidden = false;
  const from = builtFromOf(s, scene);
  if (from !== builtFrom) {
    builtFrom = from;
    buildStrip(box, scene);
  }
  const cost = box.querySelector<HTMLElement>(".scost")!;
  cost.textContent = cost.title = costText(scene);
  // the values as the show has them; the control in hand stays as it is
  for (const c of box.querySelectorAll<Control>(".ctrl")) {
    const param = (scene.params ?? []).find((q) => q.name === c.dataset.name);
    if (!param || c.dataset.name === editing) continue;
    c.sync(scene.animationValues?.[param.name] ?? scene.controls.values?.[param.name] ?? param.default, scene.hues?.[param.name]);
  }
  box.querySelectorAll(".slots .slot").forEach((b, k) => b.classList.toggle("full", !!scene.controls.presets?.[k + 1]));
}
