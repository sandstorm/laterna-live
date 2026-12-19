// SEL: the selected scene's controls (values live wherever it runs, saved per scene; 14 preset slots: tap recalls,
// hold stores; reset; 🎲 picks new floats, colours and points within their ranges). Built again when the scene or its
// controls change; the values are synced into it with every state.
import { byId, html } from "../common.ts";
import type { Scene, UiState } from "../generated/index.ts";
import { message, redraw } from "./link.ts";
import { layout, nameOf, restartOf } from "./layout.ts";
import { control, editing, stopEditing, hasFader, AUDIO, type Control } from "./controls.ts";
import { settings, settingsOpen } from "./settings.ts";
import { followText } from "./follow.ts";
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
  message({ sel: id });
  keepSelected(id);
  redraw();
}

/** Takes over the show's SEL from a state; the page's own pick goes there first if the show has none. */
export function syncSelected(s: UiState): void {
  const now = s.sel ?? null;
  if (showsSel === undefined) {
    showsSel = now;
    if (now === null && selected) {
      showsSel = selected;
      message({ sel: selected });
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
function presetSlot(e: Scene, slot: number): HTMLButtonElement {
  const button = html<HTMLButtonElement>`<button class="slot" title="tap: recall · hold: store">${slot}</button>`;
  let holdTimer: ReturnType<typeof setTimeout> | null = null;
  let stored = false;
  const stopHolding = () => {
    if (holdTimer !== null) clearTimeout(holdTimer);
    holdTimer = null;
    button.classList.remove("holding");
  };
  const store = () => {
    stopHolding();
    stored = true;
    message({ preset: { id: e.id, slot, op: "store" } });
    button.classList.add("flash");
    setTimeout(() => button.classList.remove("flash"), 300);
  };
  button.onpointerdown = (ev) => {
    ev.preventDefault();
    stored = false;
    button.classList.add("holding");
    holdTimer = setTimeout(store, HOLD_MS);
  };
  button.onpointerup = () => {
    const wasHeld = holdTimer !== null;
    stopHolding();
    if (wasHeld && !stored) message({ preset: { id: e.id, slot, op: "recall" } });
  };
  button.onpointerleave = button.onpointercancel = stopHolding;
  button.oncontextmenu = (ev) => ev.preventDefault();
  return button;
}

/** The strip's head: the name with the kind and cost, the settings; the presets, 🎲 and reset; edit ↗ and ✕. */
function stripHead(e: Scene): HTMLElement {
  const slots: HTMLElement[] = [];
  for (let k = 1; k <= PRESET_SLOTS; k++) {
    slots.push(presetSlot(e, k));
    if (k === 7) slots.push(html`<button class="rnd" title="new floats, colours and points within their ranges" onclick=${() => message({ randomize: e.id })}>🎲</button>`);
  }
  slots.push(html`<button class="reset" title="the patch's own values, nothing follows the beat" onclick=${() => message({ reset: e.id })}>reset</button>`);
  return html`<div class="shead">
    <div class="sname">
      <div class="sline"><b>${nameOf(e.id)}</b><span class="skind">${e.kind}</span><span class="scost"></span></div>
      ${settings(e, false)}
    </div>
    <div class="slots">${slots}</div>
    ${e.edit ? html`<a class="sbtn" href=${e.edit} target="_blank">edit ↗</a>` : null}
    <button class="sbtn" onclick=${() => select(null)}>✕</button>
    ${settingsOpen ? settings(e, true) : null}
  </div>`;
}

/** What the strip says when the scene has no controls. */
function noControls(e: Scene): string {
  if (e.kind !== "cables") return "No controls.";
  if (!e.paramsKnown) return "Its variables show here once it has loaded (cue it).";
  return "No controls: this patch has no variables. Add them in the editor (Ops.Vars.VarSetNumber / Bool / String) and read them where needed.";
}

/** Builds the strip of scene `e`: the head, then all controls side by side: the faders in the scene's order, as on
 *  the APC, then the others. */
function buildStrip(box: HTMLElement, e: Scene): void {
  stopEditing();
  const faders: Control[] = [];
  const others: Control[] = [];
  for (const p of e.params ?? []) {
    const c = control(e, p);
    c.dataset.name = p.name;
    if (hasFader(p)) faders.push(c);
    else {
      c.classList.add("other", p.kind);
      others.push(c);
    }
  }
  box.replaceChildren(stripHead(e), html`<div class="faders">${faders}${others}</div>`);
  if (!(e.params ?? []).some((p) => p.name !== AUDIO)) box.append(html`<p class="dim">${noControls(e)}</p>`);
}

/** What the strip is built from: the scene, its controls and what they follow, its settings. (Of what a value
 *  follows only its button shows something: not built again while the ends are dragged.) */
function builtFromOf(s: UiState, e: Scene): string {
  const l = layout();
  const follows = (e.params ?? []).map((p) => followText(e.anims?.[p.name]));
  const scene = [e.id, l.names[e.id], settingsOpen, restartOf(l, e), l.cap[e.id], l.scale[e.id], l.vis, s.active];
  const controls = [e.params, e.paramsKnown, e.images ?? null, s.mes[s.active]?.size ?? ""];
  return JSON.stringify([follows, scene, controls]);
}

/** The SEL strip for the selected scene: built when it changed, its values and presets synced with every state. */
export function renderStrip(s: UiState): void {
  const box = byId("strip");
  const e = s.entries.find((x) => x.id === selected);
  for (const b of byId("grid").querySelectorAll<HTMLElement>(".selb")) b.classList.toggle("on", b.dataset.sel === selected);
  if (!e) {
    box.hidden = true;
    builtFrom = "";
    if (!byId("flyfollow").hidden) closeFlyout();
    return;
  }
  box.hidden = false;
  const from = builtFromOf(s, e);
  if (from !== builtFrom) {
    builtFrom = from;
    buildStrip(box, e);
  }
  const cost = box.querySelector<HTMLElement>(".scost")!;
  cost.textContent = cost.title = costText(e);
  // the values as the show has them; the control in hand stays as it is
  for (const c of box.querySelectorAll<Control>(".ctrl")) {
    const p = (e.params ?? []).find((q) => q.name === c.dataset.name);
    if (!p || c.dataset.name === editing) continue;
    c.sync(e.animValues?.[p.name] ?? e.values?.[p.name] ?? p.default, e.hues?.[p.name]);
  }
  box.querySelectorAll(".slots .slot").forEach((b, k) => b.classList.toggle("full", !!e.presets?.[k]));
}
