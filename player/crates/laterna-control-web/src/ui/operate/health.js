// Does it play well? Per ME the dropped frames and the load over the last minute (sparklines), a scene's cost on its button.
import { $, el } from "../common.js";
import { layout, nameOf } from "./layout.js";
import { percent } from "./widgets.js";

const SVG = "http://www.w3.org/2000/svg";
const ON_AIR = "#d63a2e", PREVIEW = "#3fa34d", REST = "#8a8a8a", WARN = "#e8c547", BAD = "#ff6a60";

/** the load of each ME, one value a second for the last minute (this page's own record): name -> [[second, load, on air, preview, rest]] (the
    last three: the GPU's) */
const loads = new Map();

/** a sparkline with its title and, beside it, its value now: `marks` = [element, attributes, tooltip] */
function spark(title, hint, marks, value, note) {
  const box = el("div", "spark"), svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 240 30");
  for (const [tag, attrs, tip] of marks) {
    const m = document.createElementNS(SVG, tag);
    for (const [k, v] of Object.entries(attrs)) m.setAttribute(k, v);
    if (tip) { const t = document.createElementNS(SVG, "title"); t.textContent = tip; m.append(t); }
    svg.append(m);
  }
  const val = el("span", "val", value);
  const small = el("small");
  small.append(...[note].flat());
  val.append(small);
  box.title = hint;
  box.append(el("span", "cap", title), svg, val);
  return box;
}

/** this second's load, for the sparkline */
export function recordLoad(b) {
  const now = Math.floor(Date.now() / 1000), h = b.health;
  const past = (loads.get(b.name) ?? []).filter(([s]) => now - s < 60);
  if (h?.headroom != null && past.at(-1)?.[0] !== now) {
    const g = b.gpuParts ?? { air: 0, preview: 0 };
    past.push([now, 1 - h.headroom, g.air, g.preview, Math.max(0, (h.load?.gpu ?? 0) - g.air - g.preview)]);
  }
  loads.set(b.name, past);
}

/** dropped frames and load of an ME over the last minute, and what is wrong */
function healthLine(b) {
  const h = b.health, box = el("div", "health");
  const ago = (s) => (s ? `${s} s ago` : "now");

  // a bar per second with drops; a fifth of the second's frames fills the height
  const full = Math.max(1, 200 / (h.paceMs || 20));
  const bars = [["line", { x1: 0, x2: 240, y1: 29, y2: 29, stroke: "#3a3a3a" }]];
  h.recent.forEach((n, i) => {
    if (!n) return;
    const y = Math.max(6, Math.min(1, n / full) * 28);
    bars.push(["rect", { x: i * 4, width: 3, y: 30 - y, height: y, rx: 1, fill: n < full / 2 ? WARN : BAD }, `${ago(59 - i)}: ${n} dropped`]);
  });
  const uneven = h.unevenHz && !h.recent.slice(-10).some((n) => n);
  box.append(spark("Dropped frames · last minute", "a dropped frame: the display had no new picture, the one before it stayed for one more. Smooth: none in the last 10 seconds", bars,
    b.error ? "✕ stopped" : h.smooth ? "✓ smooth" : uneven ? "✕ uneven" : "✕ stutters", h.dropped ? `${h.dropped} dropped` : "none dropped"));

  // the load against what a frame has time for (the top)
  const now = Math.floor(Date.now() / 1000), used = h.headroom != null ? 1 - h.headroom : null;
  const past = (loads.get(b.name) ?? []).filter(([s]) => now - s < 60);
  const x = (s) => 238 - (now - s) * 4, y = (u) => 28 - Math.min(1, u) * 26;
  const line = [["line", { x1: 0, x2: 240, y1: 2, y2: 2, stroke: "#5a5a5a", "stroke-dasharray": "2 3" }]];
  // what uses the GPU, stacked: on air (red), preview (green), the rest (grey)
  for (const [s, , ...parts] of past) {
    let top = 28;
    parts.forEach((u, k) => {
      const hgt = Math.min(u * 26, top - 2);
      if (hgt <= 0) return;
      top -= hgt;
      line.push(["rect", { x: x(s) - 2, width: 4, y: top.toFixed(1), height: hgt.toFixed(1), fill: [ON_AIR, PREVIEW, REST][k] }, `${ago(now - s)}: ${["on air", "preview", "mixer and the rest"][k]} ${percent(u)}`]);
    });
  }
  // the fullest part, where that is not the GPU
  let path = "";
  past.forEach(([s, u, ...parts], i) => { if (u > parts.reduce((a, c) => a + c, 0) + 0.02) path += `${path && s - past[i - 1][0] < 4 ? "L" : "M"}${x(s)} ${y(u).toFixed(1)}`; });
  const last = past.slice(-5), over = (k) => last.reduce((a, v) => a + v[k], 0) / (last.length || 1), mean = over(1);
  if (path) line.push(["path", { d: path, fill: "none", stroke: "#e6e6e6", "stroke-width": 1.5, "stroke-linejoin": "round", "stroke-linecap": "round" }]);
  const l = h.load;
  const parts = l ? `\n\nGPU ${l.gpu != null ? percent(l.gpu) + " (all patches and MEs)" : "not measured"}\npatch ${percent(l.patch)} (computing ${percent(l.patchWork)}, waiting ${percent(Math.max(0, l.patch - l.patchWork))})\nmixer CPU ${percent(l.mixer)}` : "";
  box.append(spark("Load · last minute", "how much of a frame's time is used; at the dashed line (100 %) frames drop. Red: the patches on air, green: preview, grey: the mixer and the rest (all GPU); a white line: the CPU, where it is the limit. With little to do the Mac slows its GPU down, so a light patch can show 30 % too" + parts, line,
    used == null ? "–" : (mean >= 0.9 ? "⚠ " : "") + percent(mean), used == null ? (b.pgm ? "measuring" : "nothing on air") : h.limit !== "GPU" ? `limit: ${h.limit}` : [[ON_AIR, 2, "PGM"], [PREVIEW, 3, "PVW"], [REST, 4, "rest"]].map(([c, k, n]) => {
      const sp = el("span", "", "■");
      sp.style.color = c;
      const part = el("span");
      part.append(sp, `${n} ${Math.round(over(k) * 100)} `);
      return part;
    })));

  const why = [];
  if (h.unevenHz) why.push(`uneven motion: the display refreshes at ${Math.round(h.unevenHz)} Hz, this ME sends ${Math.round(1000 / h.paceMs)} frames a second`);
  const cap = b.pgm && layout().cap[b.pgm.name];
  if (cap) why.push(`${nameOf(b.pgm.name)} is set to ${cap.fps} renders a second`);
  if (h.cause) why.push(`last drop: ${h.cause}`);
  const text = el("span", "why", why.join(" · ") || "\u00a0");
  text.title = why.join("\n");
  box.append(text);
  return box;
}

export function renderHealth(s) {
  $("health").replaceChildren(...s.mes.filter((b) => b.health).flatMap((b) => [el("h4", "", `${b.name} · ${b.size[0]}×${b.size[1]} · ${b.fps.toFixed(0)} fps`), healthLine(b)]));
}

/** a patch's cost on its button: the bar against the active ME's frame period */
export function showCost(d, e, periodMs, cap) {
  // only while the patch runs (measured in the last seconds)
  const c = e?.cost?.live ? e.cost : null;
  const bar = d.querySelector(".cost > span"), txt = d.querySelector(".ms");
  if (!bar || !txt) return;
  // the larger of CPU and GPU time: whichever the frame waits for
  const frac = c ? Math.max(c.ms, c.gpuMs ?? 0) / periodMs : 0;
  bar.style.width = `${Math.min(100, frac * 100)}%`;
  bar.parentElement.className = "cost" + (frac > 0.75 ? " hot" : frac > 0.4 ? " warm" : "");
  txt.textContent = !c ? "" : `${Math.max(c.ms, c.gpuMs ?? 0).toFixed(1)}${cap || c.fps < 0.9 * (1000 / periodMs) ? ` · ${c.fps.toFixed(0)}/s` : ""}`;
  txt.title = c ? `per frame ${c.ms.toFixed(2)} ms (max ${c.maxMs.toFixed(1)}; ${c.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${c.gpuMs != null ? c.gpuMs.toFixed(2) + " ms" : "not measured"}, ${c.fps.toFixed(1)} frames/s, waited for the GPU turn ${c.turnMs.toFixed(1)} ms` : "";
}

export function costText(e) {
  const c = e.cost?.live ? e.cost : null;
  return c ? `${c.ms.toFixed(2)} ms per frame (max ${c.maxMs.toFixed(1)}; ${c.cpuMs.toFixed(2)} computing, the rest waiting), GPU ${c.gpuMs != null ? c.gpuMs.toFixed(2) + " ms" : "not measured"}, ${c.fps.toFixed(1)} frames a second`
    : "Not running: the cost shows while it runs.";
}
