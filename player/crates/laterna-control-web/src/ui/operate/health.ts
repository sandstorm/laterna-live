// Does it play well? Per ME the dropped frames and the load over the last minute (sparklines), a scene's cost on its button.
import { byId, html, svg } from "../common.ts";
import type { Cost, FrameRateCap, Health, Me, Scene, UiState } from "../generated/index.ts";
import { nameOf } from "./arrangement.ts";
import { lookById } from "./looks.ts";
import { percent } from "./widgets.ts";

const ON_AIR = "#d63a2e";
const PREVIEW = "#3fa34d";
const REST = "#8a8a8a";
const WARN = "#e8c547";
const BAD = "#ff6a60";
/** the GPU's parts as the load's bars stack them */
const GPU_PARTS = [
  { color: ON_AIR, name: "on air", short: "PGM" },
  { color: PREVIEW, name: "preview", short: "PVW" },
  { color: REST, name: "mixer and the rest", short: "rest" },
];

/** a second of an ME's load: [second, load, GPU on air, GPU preview, GPU rest] */
type LoadSecond = [number, number, number, number, number];
/** the load of each ME, a value a second for the last minute (this page's own record), by ME name */
const loads = new Map<string, LoadSecond[]>();

const secondsAgo = (seconds: number) => (seconds ? `${seconds} s ago` : "now");
const thisSecond = () => Math.floor(Date.now() / 1000);

/** the last minute of the ME's load */
function lastMinute(me: Me): LoadSecond[] {
  const now = thisSecond();
  return (loads.get(me.name) ?? []).filter(([second]) => now - second < 60);
}

/** Records this second's load of the ME, for the sparkline. */
export function recordLoad(me: Me): void {
  const now = thisSecond();
  const health = me.health;
  const past = lastMinute(me);
  if (health?.headroom != null && past.at(-1)?.[0] !== now) {
    const gpu = me.gpuParts ?? { air: 0, preview: 0 };
    const rest = Math.max(0, (health.load?.gpu ?? 0) - gpu.air - gpu.preview);
    past.push([now, 1 - health.headroom, gpu.air, gpu.preview, rest]);
  }
  loads.set(me.name, past);
}

/** A sparkline with its title and, beside it, its value now (and a note under that). */
function sparkline(title: string, hint: string, marks: SVGElement[], value: string, note: string | Node[]): HTMLElement {
  return html`<div class="spark" title=${hint}>
    <span class="cap">${title}</span>
    <svg viewBox="0 0 240 30">${marks}</svg>
    <span class="val">${value}<small>${note}</small></span>
  </div>`;
}

/** an SVG mark with a tooltip */
function withTip(mark: SVGElement, tip: string): SVGElement {
  mark.append(svg`<title>${tip}</title>`);
  return mark;
}

/** Dropped frames: a bar per second with drops; a fifth of the second's frames fills the height. */
function droppedFrames(me: Me, health: Health): HTMLElement {
  const full = Math.max(1, 200 / (health.paceMs || 20));
  const bars: SVGElement[] = [svg`<line x1="0" x2="240" y1="29" y2="29" stroke="#3a3a3a" />`];
  health.recent.forEach((dropped, i) => {
    if (!dropped) return;
    const height = Math.max(6, Math.min(1, dropped / full) * 28);
    const color = dropped < full / 2 ? WARN : BAD;
    const bar = svg`<rect x=${i * 4} width="3" y=${30 - height} height=${height} rx="1" fill=${color} />`;
    bars.push(withTip(bar, `${secondsAgo(59 - i)}: ${dropped} dropped`));
  });
  const uneven = me.displayFit?.fit === "uneven" && !health.recent.slice(-10).some((n) => n);
  const verdict = me.error ? "✕ stopped" : health.smooth ? "✓ smooth" : uneven ? "✕ uneven" : "✕ stutters";
  return sparkline("Dropped frames · last minute",
    "a dropped frame: the display had no new picture, the one before it stayed for one more. Smooth: none in the last 10 seconds",
    bars, verdict, health.dropped ? `${health.dropped} dropped` : "none dropped");
}

/** The load against what a frame has time for (the top): what uses the GPU, stacked (on air, preview, the rest),
 *  and a white line for the CPU where that is the limit. */
function loadLine(me: Me, health: Health): HTMLElement {
  const now = thisSecond();
  const used = health.headroom != null ? 1 - health.headroom : null;
  const past = lastMinute(me);
  const x = (second: number) => 238 - (now - second) * 4;
  const y = (used: number) => 28 - Math.min(1, used) * 26;
  const marks: SVGElement[] = [svg`<line x1="0" x2="240" y1="2" y2="2" stroke="#5a5a5a" stroke-dasharray="2 3" />`];
  for (const [second, , ...parts] of past) {
    let top = 28;
    parts.forEach((part, k) => {
      const height = Math.min(part * 26, top - 2);
      if (height <= 0) return;
      top -= height;
      const bar = svg`<rect x=${x(second) - 2} width="4" y=${top.toFixed(1)} height=${height.toFixed(1)} fill=${GPU_PARTS[k].color} />`;
      marks.push(withTip(bar, `${secondsAgo(now - second)}: ${GPU_PARTS[k].name} ${percent(part)}`));
    });
  }
  // the fullest part, where that is not the GPU
  let path = "";
  past.forEach(([second, total, ...parts], i) => {
    const gpu = parts.reduce((sum, part) => sum + part, 0);
    if (total <= gpu + 0.02) return;
    const continues = path && second - past[i - 1][0] < 4;
    path += `${continues ? "L" : "M"}${x(second)} ${y(total).toFixed(1)}`;
  });
  if (path) marks.push(svg`<path d=${path} fill="none" stroke="#e6e6e6" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" />`);

  const lastFive = past.slice(-5);
  const meanOf = (k: number) => lastFive.reduce((sum, second) => sum + second[k], 0) / (lastFive.length || 1);
  const mean = meanOf(1);
  const value = used == null ? "–" : (mean >= 0.9 ? "⚠ " : "") + percent(mean);
  let note: string | Node[];
  if (used == null) note = me.program ? "measuring" : "nothing on air";
  else if (health.limit !== "GPU") note = `limit: ${health.limit}`;
  else note = GPU_PARTS.map((part, k) => html`<span><span style=${{ color: part.color }}>■</span>${part.short} ${Math.round(meanOf(k + 2) * 100)} </span>`);
  return sparkline("Load · last minute", loadHint(health), marks, value, note);
}

/** The load's tooltip: what it shows, and its parts now. */
function loadHint(health: Health): string {
  const hint =
    "how much of a frame's time is used; at the dashed line (100 %) frames drop. Red: the patches on air, green: preview, grey: the mixer and the rest (all GPU); a white line: the CPU, where it is the limit. With little to do the Mac slows its GPU down, so a light patch can show 30 % too";
  const load = health.load;
  if (!load) return hint;
  const gpu = load.gpu != null ? percent(load.gpu) + " (all patches and MEs)" : "not measured";
  const waiting = percent(Math.max(0, load.patch - load.patchWork));
  return hint + `\n\nGPU ${gpu}\npatch ${percent(load.patch)} (computing ${percent(load.patchWork)}, waiting ${waiting})\nmixer CPU ${percent(load.mixer)}`;
}

/** Why it does not play well, in words. */
function reasons(me: Me, health: Health): string[] {
  const why: string[] = [];
  if (me.displayFit?.fit === "uneven") why.push(`uneven motion: the display refreshes at ${Math.round(me.displayFit.hz)} Hz, this ME sends ${Math.round(1000 / health.paceMs)} frames a second`);
  const cap = me.program && lookById(me.program.scene).frameRateCap;
  if (me.program && cap) why.push(`${nameOf(me.program.scene)} is set to ${cap.fps} renders a second`);
  if (health.cause) why.push(`last drop: ${health.cause}`);
  return why;
}

/** An ME's dropped frames and load over the last minute, and what is wrong. */
function healthLine(me: Me, health: Health): HTMLElement {
  const why = reasons(me, health);
  return html`<div class="health">
    ${droppedFrames(me, health)}
    ${loadLine(me, health)}
    <span class="why" title=${why.join("\n")}>${why.join(" · ") || "\u00a0"}</span>
  </div>`;
}

/** The health of every ME (behind ⋯). */
export function renderHealth(state: UiState): void {
  const lines = state.mes.flatMap((me) => {
    if (!me.health) return [];
    return [html`<h4>${me.name} · ${me.size[0]}×${me.size[1]} · ${me.measuredFps.toFixed(0)} fps</h4>`, healthLine(me, me.health)];
  });
  byId("health").replaceChildren(...lines);
}

/** the cost shown: the larger of CPU and GPU time, whichever the frame waits for */
const frameMs = (cost: Cost) => Math.max(cost.ms, cost.gpuMs ?? 0);
const gpuText = (cost: Cost) => (cost.gpuMs != null ? cost.gpuMs.toFixed(2) + " ms" : "not measured");

/** A scene's cost on its button: the bar against the active ME's frame period, only while it runs. */
export function showCost(button: HTMLElement, scene: Scene | undefined, periodMs: number, cap: FrameRateCap | undefined): void {
  const cost = scene?.cost?.live ? scene.cost : null;
  const bar = button.querySelector<HTMLElement>(".cost > span");
  const text = button.querySelector<HTMLElement>(".ms");
  if (!bar || !text) return;
  const share = cost ? frameMs(cost) / periodMs : 0;
  bar.style.width = `${Math.min(100, share * 100)}%`;
  bar.parentElement!.className = "cost" + (share > 0.75 ? " hot" : share > 0.4 ? " warm" : "");
  if (!cost) {
    text.textContent = "";
    text.title = "";
    return;
  }
  const slower = cap || cost.fps < 0.9 * (1000 / periodMs);
  text.textContent = `${frameMs(cost).toFixed(1)}${slower ? ` · ${cost.fps.toFixed(0)}/s` : ""}`;
  text.title = `per frame ${cost.ms.toFixed(2)} ms (max ${cost.maxMs.toFixed(1)}; ${cost.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${gpuText(cost)}, ${cost.fps.toFixed(1)} frames/s, waited for the GPU turn ${cost.turnMs.toFixed(1)} ms`;
}

/** A scene's cost in words. */
export function costText(scene: Scene): string {
  const cost = scene.cost?.live ? scene.cost : null;
  if (!cost) return "Not running: the cost shows while it runs.";
  return `${cost.ms.toFixed(2)} ms per frame (max ${cost.maxMs.toFixed(1)}; ${cost.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${gpuText(cost)}, ${cost.fps.toFixed(1)} frames a second`;
}
