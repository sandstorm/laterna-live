// The colour wheel in the SEL strip: the scene's colours as dots at their hue (the stronger, the farther out), and how they are
// connected. Connected, a dot turned turns all of them; the show does that (laterna-core's color_wheel).
import { html, classes } from "../common.ts";
import type { Harmony, Param, ParamValue, Scene } from "../generated/index.ts";
import { onScene, send } from "./link.ts";
import { sendSoon } from "./editing.ts";
import { toHex } from "./widgets.ts";

/** the harmonies: their button and what they do */
const HARMONIES: [Harmony | null, string, string][] = [
  [null, "free", "each colour on its own"],
  ["similar", "similar", "neighbours on the wheel"],
  ["monochrome", "one hue", "all in the hue of colA"],
  ["complementary", "opposite", "colB opposite colA"],
  ["splitComplementary", "split", "colB and colC beside the opposite of colA"],
  ["triad", "triad", "a third of the wheel apart"],
];

/** the wheel; `show(valueOf, harmony, keptBy)` puts the dots where the show's colours are; `keptBy`: the ME whose kept colours they are */
export type Wheel = HTMLDivElement & { show(valueOf: (param: Param) => ParamValue, harmony: Harmony | null, keptBy: string | null): void };

/** A colour's hue (0..1, once around from red) and strength (0..1). */
function hueOf([r, g, b]: number[]): { hue: number; strong: number } {
  const max = Math.max(r, g, b);
  const range = max - Math.min(r, g, b);
  if (range < 1e-6) return { hue: 0, strong: 0 };
  const sixth = max === r ? (((g - b) / range) % 6 + 6) % 6 : max === g ? (b - r) / range + 2 : (r - g) / range + 4;
  return { hue: sixth / 6, strong: range / max };
}

/** Whether `param` is one of the colours the wheel connects. */
function connects(param: Param): boolean {
  return param.kind === "color" && /^(colA|colB|colC|colBg)$/.test(param.label);
}

/** One colour's dot: dragged around, it sends its hue. */
function dot(scene: Scene, param: Param, disc: () => HTMLElement): HTMLElement {
  /** the hue under the pointer: sent as where the colour's fader is (the hues are its middle 80 %) */
  const turn = (ev: PointerEvent) => {
    const at = disc().getBoundingClientRect();
    const angle = Math.atan2(ev.clientX - at.left - at.width / 2, at.top + at.height / 2 - ev.clientY);
    const hue = (angle / (2 * Math.PI) + 1) % 1;
    sendSoon(scene.id + "\n" + param.name, onScene(scene.id, { do: "hue", name: param.name, pos: 0.1 + 0.8 * hue }));
  };
  const grab = (ev: PointerEvent) => element.setPointerCapture(ev.pointerId);
  const drag = (ev: PointerEvent) => {
    if (element.hasPointerCapture(ev.pointerId)) turn(ev);
  };
  const name = param.label.replace("col", "");
  const element = html`<i class=${classes("hue-dot", name === "A" && "main")} data-name=${param.name} title=${param.label} onpointerdown=${grab} onpointermove=${drag}>${name}</i>`;
  return element;
}

/** The wheel of `scene`; null: it has no main colour, or no other to connect to it. */
export function colorWheel(scene: Scene): Wheel | null {
  const params = (scene.params ?? []).filter(connects);
  if (params.length < 2 || !params.some((param) => param.label === "colA")) return null;
  const dots = params.map((param) => dot(scene, param, () => disc));
  const disc: HTMLElement = html`<div class="disc">${dots}</div>`;
  const buttons = HARMONIES.map(([harmony, label, hint]) => {
    /** this harmony from now on */
    const choose = () => send(onScene(scene.id, { do: "setHarmony", harmony }));
    return html`<button title=${hint} onclick=${choose}>${label}</button>`;
  });
  const box = html<HTMLDivElement>`<div class="ctrl other wheel">
    <div class="cl"><b>colours</b><span class="whose">connected</span></div>
    <div class="wheelrow">${disc}<div class="mseg">${buttons}</div></div>
  </div>`;
  const show: Wheel["show"] = (valueOf, harmony, keptBy) => {
    box.querySelector(".whose")!.textContent = keptBy ? `kept on ${keptBy}` : "connected";
    params.forEach((param, k) => {
      const color = valueOf(param);
      if (!Array.isArray(color)) return;
      const { hue, strong } = hueOf(color);
      dots[k].style.left = `${50 + 40 * strong * Math.sin(hue * 2 * Math.PI)}%`;
      dots[k].style.top = `${50 - 40 * strong * Math.cos(hue * 2 * Math.PI)}%`;
      dots[k].style.background = toHex(color);
    });
    buttons.forEach((button, k) => button.classList.toggle("on", HARMONIES[k][0] === harmony));
  };
  return Object.assign(box, { show });
}
