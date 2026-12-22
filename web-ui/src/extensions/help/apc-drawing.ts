import { svg } from "../../hosts/dom/dom.ts";
import { exampleLight, MODE_BUTTONS, padPart, ROW_LABELS, SIDE_BUTTONS, type ApcButton } from "./model/apc-map.ts";

/** Room left of the pads for the rows' names (px). */
const LEFT = 62;
const TOP = 14;
const PAD = { w: 40, h: 28, step: 48, rowStep: 36 };
const GRID_W = 8 * PAD.step - 8;
const GRID_H = 8 * PAD.rowStep - 8;
const SIDE_X = LEFT + GRID_W + 22;
const MODES_Y = TOP + GRID_H + 24;
const FADER = { top: MODES_Y + 22, h: 120 };
/** Where the faders' caps stand in the picture (0 at the bottom). */
const FADER_AT = [0.7, 0.35, 0.9, 0.5, 0.15, 0.6, 0.8, 0.25, 0];
const WIDTH = SIDE_X + 92;
const HEIGHT = FADER.top + FADER.h + 30;

const padX = (col: number) => LEFT + col * PAD.step;
const padY = (row: number) => TOP + row * PAD.rowStep;
const columnX = (col: number) => padX(col) + PAD.w / 2;

/** The APC mini mk2, drawn as it lights in an example; every part carries `data-part`. */
export function apcDrawing(): SVGElement {
  return svg`<svg class="device" viewBox=${`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label="APC mini mk2">
    <rect class="device__body" x="2" y="2" width=${WIDTH - 4} height=${HEIGHT - 4} rx="10"/>
    ${pads()}
    ${SIDE_BUTTONS.map((button, k) => sideButton(button, k))}
    ${MODE_BUTTONS.map((button, k) => round(button, columnX(k), MODES_Y, "red"))}
    ${round({ part: "shift", label: "", printed: "", lit: false }, SIDE_X, MODES_Y, "green")}
    ${label("shift", [SIDE_X + 16, MODES_Y + 4], "SHIFT")}
    ${FADER_AT.map((at, k) => fader(k, at))}
  </svg>`;
}

function pads(): SVGElement[] {
  const out: SVGElement[] = [];
  for (let row = 0; row < 8; row++) {
    out.push(label(padPart(row, 0), [LEFT - 8, padY(row) + PAD.h / 2 + 4], ROW_LABELS[row], "end"));
    for (let col = 0; col < 8; col++) out.push(pad(row, col));
  }
  return out;
}

function pad(row: number, col: number): SVGElement {
  const light = exampleLight(row, col);
  const look = light ? `device__pad--${light.colour}${light.dim ? " device__pad--dim" : ""}` : "device__pad--off";
  return svg`<rect class=${`device__part device__pad ${look}`} data-part=${padPart(row, col)} x=${padX(col)} y=${padY(row)} width=${PAD.w} height=${PAD.h} rx="3"/>`;
}

function sideButton(button: ApcButton, k: number): SVGElement {
  const y = padY(k) + PAD.h / 2;
  return svg`<g>
    ${round(button, SIDE_X, y, "green")}
    ${label(button.part, [SIDE_X + 16, y + (button.label ? 0 : 3)], button.label || "—")}
    <text class="device__printed" x=${SIDE_X + 16} y=${y + 10}>${button.printed}</text>
  </g>`;
}

/** A round button; lit in `colour` (the mk2's right buttons are green, those over the faders red). */
function round({ part, lit, printed }: ApcButton, x: number, y: number, colour: "red" | "green"): SVGElement {
  return svg`<circle class=${`device__part device__round${lit ? ` device__round--${colour}` : ""}`} data-part=${part} cx=${x} cy=${y} r="9"><title>${printed}</title></circle>`;
}

function fader(k: number, at: number): SVGElement {
  const x = k < 8 ? columnX(k) : SIDE_X;
  const part = k < 8 ? "faders" : "t-bar";
  const capY = FADER.top + (1 - at) * (FADER.h - 14);
  return svg`<g class="device__part device__fader" data-part=${part}>
    <rect class="device__slot" x=${x - 3} y=${FADER.top} width="6" height=${FADER.h} rx="3"/>
    <rect class="device__cap" x=${x - 14} y=${capY} width="28" height="14" rx="2"/>
    <text class="device__label device__label--middle" x=${x} y=${FADER.top + FADER.h + 18}>${k < 8 ? k + 1 : "T-BAR"}</text>
  </g>`;
}

function label(part: string, [x, y]: [number, number], text: string, anchor: "start" | "end" = "start"): SVGElement {
  return svg`<text class=${`device__part device__label device__label--${anchor}`} data-part=${part} x=${x} y=${y}>${text}</text>`;
}
