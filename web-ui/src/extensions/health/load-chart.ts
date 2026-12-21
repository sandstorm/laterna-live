import type { Load, Me } from "../../generated/index.ts";
import { percent } from "../../core/values/values.ts";
import { html, svg } from "../../hosts/dom/dom.ts";
import { beyondGpu, recentMean, type LoadSecond } from "./model/load-history.ts";
import { secondsAgo, sparkline, withTip } from "./sparkline.ts";

/** The GPU's parts as the bars stack them, in the order of `LoadSecond.gpu`. */
const GPU_PARTS = [
  { color: "#d63a2e", name: "on air", short: "PGM" },
  { color: "#3fa34d", name: "preview", short: "PVW" },
  { color: "#8a8a8a", name: "mixer and the rest", short: "rest" },
];
/** All of a frame's time, and none of it (in the sparkline's box). */
const TOP = 2;
const BOTTOM = 28;
const HINT =
  "how much of a frame's time is used; at the dashed line (100 %) frames drop. Red: the patches on air, green: preview, grey: the mixer and the rest (all GPU); a white line: the CPU, where it is the limit. With little to do the Mac slows its GPU down, so a light patch can show 30 % too";

/** The load against what a frame has time for (the top): what uses the GPU, stacked, and a white line for the CPU where
 *  that is the limit. */
export function loadChart(me: Me, past: readonly LoadSecond[], now: number): HTMLElement {
  const line = cpuLine(past, now);
  const { value, note } = inWords(me, past);
  return sparkline({
    title: "Load · last minute",
    hint: HINT + partsInWords(me.health.load),
    marks: [svg`<line x1="0" x2="240" y1=${TOP} y2=${TOP} stroke="#5a5a5a" stroke-dasharray="2 3" />`, ...past.flatMap((second) => gpuBars(second, now)), ...(line ? [line] : [])],
    value,
    note,
  });
}

function xOf(second: number, now: number): number {
  return 238 - (now - second) * 4;
}

function gpuBars({ second, gpu }: LoadSecond, now: number): SVGElement[] {
  let top = BOTTOM;
  return gpu.flatMap((part, k) => {
    const height = Math.min(part * (BOTTOM - TOP), top - TOP);
    if (height <= 0) return [];
    top -= height;
    const bar = svg`<rect x=${xOf(second, now) - 2} width="4" y=${top.toFixed(1)} height=${height.toFixed(1)} fill=${GPU_PARTS[k].color} />`;
    return [withTip(bar, `${secondsAgo(now - second)}: ${GPU_PARTS[k].name} ${percent(part)}`)];
  });
}

function cpuLine(past: readonly LoadSecond[], now: number): SVGElement | null {
  const point = ({ second, used }: LoadSecond) => `${xOf(second, now)} ${(BOTTOM - Math.min(1, used) * (BOTTOM - TOP)).toFixed(1)}`;
  const path = beyondGpu(past).map((stretch) => `M${stretch.map(point).join("L")}`).join("");
  return path ? svg`<path d=${path} fill="none" stroke="#e6e6e6" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" />` : null;
}

/** The load of the last seconds, and what limits it (the GPU: with its parts). */
function inWords({ health: { headroom, limit }, program }: Me, past: readonly LoadSecond[]): { value: string; note: string | Node[] } {
  const mean = recentMean(past);
  if (headroom == null || !mean) return { value: "–", note: program ? "measuring" : "nothing on air" };
  const value = `${mean.used >= 0.9 ? "⚠ " : ""}${percent(mean.used)}`;
  if (limit !== "GPU") return { value, note: limit ? `limit: ${limit}` : "" };
  return { value, note: GPU_PARTS.map(({ color, short }, k) => html`<span><span style=${{ color }}>■</span>${short} ${Math.round(mean.gpu[k] * 100)} </span>`) };
}

function partsInWords(load: Load | null): string {
  if (!load) return "";
  const gpu = load.gpu == null ? "not measured" : `${percent(load.gpu)} (all patches and MEs)`;
  const waiting = percent(Math.max(0, load.patch - load.patchWork));
  return `\n\nGPU ${gpu}\npatch ${percent(load.patch)} (computing ${percent(load.patchWork)}, waiting ${waiting})\nmixer CPU ${percent(load.mixer)}`;
}
