// The colour picker: a tap on a colour in the SEL strip opens it. A disc for hue and strength, a slider for the brightness, any
// colour by its number; the scene's other colours are dots on the same disc (a tap picks one of them). Below: how the scene's
// colours are connected. Connected, one turned turns all of them; the show does that (laterna-core's color_wheel).
import { byId, html, classes } from "../common.ts";
import type { Harmony, Param, Scene, UiState } from "../generated/index.ts";
import { currentState, onScene, send } from "./link.ts";
import { lookOf } from "./looks.ts";
import { setParam } from "./editing.ts";
import { closeFlyout, openFlyout, placeFlyout } from "./flyout.ts";
import { fillTrack, fromHex, toHex, type Color } from "./widgets.ts";

/** the harmonies: their button and what they do */
const HARMONIES: [Harmony | null, string, string][] = [
  [null, "free", "each colour on its own"],
  ["similar", "similar", "neighbours on the wheel"],
  ["monochrome", "one hue", "all in the hue of colA"],
  ["complementary", "opposite", "colB opposite colA"],
  ["splitComplementary", "split", "colB and colC beside the opposite of colA"],
  ["triad", "triad", "a third of the wheel apart"],
];

/** hue (0..1, once around from red), strength and brightness (0..1) */
type Hsv = { hue: number; strong: number; bright: number };

function hsvOf([r, g, b]: number[]): Hsv {
  const max = Math.max(r, g, b);
  const range = max - Math.min(r, g, b);
  if (range < 1e-6) return { hue: 0, strong: 0, bright: max };
  const sixth = max === r ? (((g - b) / range) % 6 + 6) % 6 : max === g ? (b - r) / range + 2 : (r - g) / range + 4;
  return { hue: sixth / 6, strong: range / max, bright: max };
}
function colorOf({ hue, strong, bright }: Hsv, alpha: number): Color {
  const channel = (n: number) => {
    const k = (n + hue * 6) % 6;
    return bright - bright * strong * Math.min(1, Math.max(0, Math.min(k, 4 - k)));
  };
  return [channel(5), channel(3), channel(1), alpha];
}

/** What is open: the scene, the colour picked in it, how it is shown; null: closed. */
let open: { scene: string; name: string; show: (scene: Scene, state: UiState) => void } | null = null;
/** the colour in hand (dragged): the show's states leave it alone */
let held = false;

function colorNow(scene: Scene, param: Param): number[] {
  const value = scene.animationValues?.[param.name] ?? scene.controls.values?.[param.name] ?? param.default;
  return Array.isArray(value) ? value : [0, 0, 0, 1];
}
/** The harmonies connect the colours with a role (colA…); there must be a main one and another. */
function connects(params: Param[]): boolean {
  const roles = params.filter((param) => /^(colA|colB|colC|colBg)$/.test(param.label));
  return roles.length > 1 && roles.some((param) => param.label === "colA");
}

/** The picker of the colour `param` among the colours `params` of `scene`; returns it with what shows the show's values. */
function build(scene: Scene, param: Param, params: Param[], pick: (param: Param) => void): { parts: HTMLElement; show: (scene: Scene, state: UiState) => void } {
  const follows = !!scene.controls.animations?.[param.name];
  let now: Hsv = { hue: 0, strong: 0, bright: 1 };
  let alpha = 1;

  const dots = params.map((other) => {
    const dot = html`<button class=${classes("hue-dot", other === param && "main")} title=${other.label}>${other.label.replace(/^col(?=.)/, "")}</button>`;
    if (other !== param) dot.onpointerdown = (ev) => (ev.stopPropagation(), pick(other));
    return dot;
  });
  const disc = html`<div class=${classes("disc", follows && "off")}>${dots}</div>`;
  const bright = html<HTMLInputElement>`<input type="range" min="0" max="1" step="0.005" disabled=${follows}>`;
  const hex = html<HTMLInputElement>`<input class="hex" type="text" maxlength="7" spellcheck="false" autocomplete="off" disabled=${follows}>`;
  const whose = html`<span class="whose"></span>`;

  /** Puts `dot` where `color` is on the disc. */
  const place = (dot: HTMLElement, { hue, strong }: Hsv, color: number[]) => {
    dot.style.left = `${50 + 45 * strong * Math.sin(hue * 2 * Math.PI)}%`;
    dot.style.top = `${50 - 45 * strong * Math.cos(hue * 2 * Math.PI)}%`;
    dot.style.background = toHex(color);
  };
  const showNow = () => {
    const color = colorOf(now, alpha);
    place(dots[params.indexOf(param)], now, color);
    if (document.activeElement !== hex) hex.value = toHex(color);
    if (document.activeElement !== bright || !held) bright.value = String(now.bright);
    fillTrack(bright);
  };
  /** `now` changed by hand: shown and sent */
  const changed = () => {
    showNow();
    setParam(scene.id, param.name, colorOf(now, alpha));
  };
  /** the hue and the strength under the pointer (black gets bright, or nothing would show) */
  const turn = (ev: PointerEvent) => {
    const at = disc.getBoundingClientRect();
    const x = (ev.clientX - at.left) / at.width - 0.5;
    const y = 0.5 - (ev.clientY - at.top) / at.height;
    now = { hue: (Math.atan2(x, y) / (2 * Math.PI) + 1) % 1, strong: Math.min(1, Math.hypot(x, y) / 0.45), bright: now.bright < 0.02 ? 1 : now.bright };
    changed();
  };
  const letGo = () => (held = false);
  disc.onpointerdown = (ev) => {
    if (follows) return;
    disc.setPointerCapture(ev.pointerId);
    held = true;
    turn(ev);
  };
  disc.onpointermove = (ev) => {
    if (held && disc.hasPointerCapture(ev.pointerId)) turn(ev);
  };
  disc.onpointerup = disc.onpointercancel = letGo;
  bright.onpointerdown = () => (held = true);
  bright.onpointerup = bright.onpointercancel = letGo;
  bright.oninput = () => {
    now = { ...now, bright: Number(bright.value) };
    changed();
  };
  /** A colour typed, with or without #. */
  hex.onchange = () => {
    const typed = hex.value.trim().replace(/^#?/, "#");
    if (/^#[0-9a-f]{6}$/i.test(typed)) {
      now = hsvOf(fromHex(typed));
      changed();
    }
    hex.blur();
  };

  const buttons = HARMONIES.map(([harmony, label, hint]) => {
    /** this harmony from now on */
    const choose = () => send(onScene(scene.id, { do: "setHarmony", harmony }));
    return html`<button title=${hint} onclick=${choose}>${label}</button>`;
  });
  const parts = html`<div class="picker">
    <h4>${param.label}${whose}</h4>
    <div class="pickrow">${disc}<div class="pickside">
      <span>brightness</span>${bright}<span>colour</span>${hex}
      ${follows ? html`<p class="dim">Follows the beat or the sound: its colours are set with the button over its fader.</p>` : null}
    </div></div>
    ${connects(params) ? html`<div class="harmony"><h4>Colours together</h4><div class="mseg">${buttons}</div></div>` : null}
  </div>`;

  const show = (scene: Scene, state: UiState) => {
    params.forEach((other, k) => {
      const color = colorNow(scene, other);
      if (other !== param) return place(dots[k], hsvOf(color), color);
      if (held) return;
      const shown = hsvOf(color);
      // a grey or a black has no hue: the one it had stays, for the way back
      now = { hue: shown.strong ? shown.hue : now.hue, strong: shown.bright ? shown.strong : now.strong, bright: shown.bright };
      alpha = color[3] ?? 1;
      showNow();
    });
    buttons.forEach((button, k) => button.classList.toggle("on", HARMONIES[k][0] === (scene.controls.harmony ?? null)));
    const me = state.mes[state.activeMe];
    whose.textContent = me?.keepsColors === "on" && lookOf(scene).role !== "key" ? `kept on ${me.name}` : "";
  };
  return { parts, show };
}

/** Fills the open picker with the colour `name` of `scene`. */
function fill(scene: Scene, name: string): void {
  const params = (scene.params ?? []).filter((param) => param.kind === "color");
  const param = params.find((param) => param.name === name);
  if (!param) return closeFlyout();
  held = false;
  const { parts, show } = build(scene, param, params, (other) => fill(currentState().scenes.find((now) => now.id === scene.id) ?? scene, other.name));
  open = { scene: scene.id, name, show };
  byId("flycolor").replaceChildren(parts);
  show(scene, currentState());
}

/** Opens the picker for the colour `name` of `scene`, beside `button`. */
export function openPicker(scene: Scene, name: string, button: HTMLElement): void {
  const panel = byId("flycolor");
  if (!openFlyout(panel, button)) return;
  fill(currentState().scenes.find((now) => now.id === scene.id) ?? scene, name);
  placeFlyout(panel, button.getBoundingClientRect());
}

/** The open picker with the show's colours; it closes when another scene is selected (`scene`: the one that is). */
export function renderPicker(scene: Scene | undefined, state: UiState): void {
  if (byId("flycolor").hidden || !open) return;
  if (scene?.id !== open.scene) return closeFlyout();
  open.show(scene, state);
}
