import { svg } from "../../hosts/dom/dom.ts";
import { EXAMPLE_LIT, keyFunction, labelLines, SPEED_EDITOR_KEYS, type SpeedEditorKey, type SpeedEditorMode } from "./model/speed-editor-map.ts";

/** One key width (px), and the room between two keys. */
const UNIT = 64;
const GAP = 6;
const MARGIN = 20;
const BLOCK_GAP = 30;
const BLOCK_X = { edit: MARGIN, middle: MARGIN + 3 * UNIT + BLOCK_GAP, right: MARGIN + 7 * UNIT + 2 * BLOCK_GAP };
const WIDTH = BLOCK_X.right + 3 * UNIT + MARGIN - GAP;
const HEIGHT = MARGIN + 6.25 * UNIT + MARGIN - GAP;

/** The Speed Editor as its keys work in `mode`: those without a function there dim; every key carries `data-part` (its
 *  function, or "none") and `data-key`. */
export function speedEditorDrawing(mode: SpeedEditorMode): SVGElement {
  return svg`<svg class="device" viewBox=${`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label="Speed Editor">
    <rect class="device__body" x="2" y="2" width=${WIDTH - 4} height=${HEIGHT - 4} rx="14"/>
    ${SPEED_EDITOR_KEYS.map((key) => (key.key === "WHEEL" ? wheel(key, mode) : keyCap(key, mode)))}
  </svg>`;
}

function place({ block, x, y, w = 1, h = 1 }: SpeedEditorKey) {
  return { x: BLOCK_X[block] + x * UNIT, y: MARGIN + y * UNIT, w: w * UNIT - GAP, h: h * UNIT - GAP };
}

function partOf(key: string, mode: SpeedEditorMode): { part: string; look: string } {
  const does = keyFunction(key, mode);
  return { part: does?.id ?? "none", look: does ? "" : " device__part--unused" };
}

function keyCap(key: SpeedEditorKey, mode: SpeedEditorMode): SVGElement {
  const { x, y, w, h } = place(key);
  const { part, look } = partOf(key.key, mode);
  const lines = labelLines(key.key);
  const lit = EXAMPLE_LIT[mode].includes(key.key);
  return svg`<g class=${`device__part device__key${look}`} data-part=${part} data-key=${key.key}>
    <rect class="device__cap device__cap--key" x=${x} y=${y} width=${w} height=${h} rx="5"/>
    ${key.led ? svg`<rect class=${`device__led${lit ? " device__led--lit" : ""}`} x=${x + w / 2 - 9} y=${y + 6} width="18" height="3" rx="1.5"/>` : null}
    ${lines.map((line, k) => svg`<text class="device__key-label" x=${x + w / 2} y=${y + h / 2 + 4 + (k - (lines.length - 1) / 2) * 11 - (key.second ? 5 : 0)}>${line}</text>`)}
    ${key.second ? svg`<text class="device__key-label device__key-label--second" x=${x + w / 2} y=${y + h - 8}>${key.second}</text>` : null}
  </g>`;
}

function wheel(key: SpeedEditorKey, mode: SpeedEditorMode): SVGElement {
  const { x, y, w, h } = place(key);
  const r = Math.min(w, h) / 2 - 4;
  const cx = x + w / 2;
  const cy = y + h / 2 + 4;
  const { part, look } = partOf(key.key, mode);
  return svg`<g class=${`device__part device__key${look}`} data-part=${part} data-key="WHEEL">
    <circle class="device__wheel" cx=${cx} cy=${cy} r=${r} />
    <g class="device__turning" data-cx=${cx} data-cy=${cy}>
      <circle class="device__wheel-rim" cx=${cx} cy=${cy} r=${r - 10} />
      <circle class="device__dimple" cx=${cx + r * 0.45} cy=${cy - r * 0.45} r="12"/>
    </g>
  </g>`;
}

/** Turns the drawn wheel in `root` (if it shows one) to `degrees`, clockwise: it follows the real one. */
export function turnWheel(root: Element, degrees: number): void {
  const turning = root.querySelector(".device__turning");
  if (turning) turning.setAttribute("transform", `rotate(${degrees % 360} ${turning.getAttribute("data-cx")} ${turning.getAttribute("data-cy")})`);
}

