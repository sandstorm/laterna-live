// Inputs Operate builds its panels from (slider, fader, name field) and how values are written.
import { el } from "../common.js";

export const percent = (x) => `${Math.round(x * 100)} %`;
export const clamp01 = (x) => Math.min(1, Math.max(0, x));
export const toHex = (c) => "#" + [0, 1, 2].map((k) => Math.round(clamp01(c?.[k] ?? 0) * 255).toString(16).padStart(2, "0")).join("");
export const fromHex = (h, a) => [1, 3, 5].map((k) => parseInt(h.slice(k, k + 2), 16) / 255).concat([a ?? 1]);
export const fmt = (v) => (Math.abs(v) >= 100 ? v.toFixed(0) : Math.abs(v) >= 10 ? v.toFixed(1) : v.toFixed(2));

/** the blue part of a slider, after its value was set */
export function fillTrack(r) {
  if (r.type === "range") r.style.setProperty("--p", Math.max(0, Math.min(1, (r.value - r.min) / (r.max - r.min))) || 0);
}
// (dragged: whichever it is)
document.addEventListener("input", (ev) => fillTrack(ev.target), true);

/** a slider (when the range is known) or a number field */
export function numberInput(min, max, value, onValue) {
  const slides = min != null && max != null && max > min;
  const inp = el("input");
  inp.type = slides ? "range" : "number";
  if (slides) { inp.min = min; inp.max = max; inp.step = (max - min) / 1000; } else inp.step = "any";
  inp.value = value;
  fillTrack(inp);
  inp.oninput = () => { const v = parseFloat(inp.value); if (Number.isFinite(v)) onValue(v); };
  return inp;
}

/** a vertical fader, up is more; .show(value) */
export function fader(min, max, value, onValue, onHold = () => {}) {
  const f = el("div", "vf"), hw = el("i", "hw");
  hw.hidden = true;
  f.append(el("i", "fill"), hw, el("i", "cap"));
  f.tabIndex = 0;
  f.setAttribute("role", "slider");
  let p = 0, from = null;
  f.show = (v) => { p = clamp01((v - min) / (max - min)) || 0; f.style.setProperty("--p", p); };
  const move = (to) => { f.show(min + clamp01(to) * (max - min)); onValue(min + p * (max - min)); };
  f.onpointerdown = (ev) => {
    if (f.classList.contains("off")) return;
    f.setPointerCapture(ev.pointerId);
    from = { y: ev.clientY, p };
    onHold(true);
  };
  // (the cap is 24 px high: it goes the fader's height less that)
  f.onpointermove = (ev) => { if (from && ev.clientY !== from.y) move(from.p + (from.y - ev.clientY) / (f.clientHeight - 24)); };
  f.onpointerup = f.onpointercancel = () => { if (from) { from = null; onHold(false); } };
  f.onkeydown = (ev) => {
    const d = { ArrowUp: 0.01, ArrowDown: -0.01 }[ev.key];
    if (d && !f.classList.contains("off")) { ev.preventDefault(); move(p + d); }
  };
  f.show(value);
  return f;
}

/** a field for a name; `usual`: what it is called without one. Saved a moment after it was left, so that the tap that left it
 *  still meets its button */
export function nameField(cls, value, usual, save) {
  const inp = el("input", "nm " + cls);
  inp.type = "text"; inp.maxLength = 60; inp.value = value; inp.placeholder = usual; inp.enterKeyHint = "done";
  inp.onkeydown = (ev) => { ev.stopPropagation(); if (ev.key === "Enter") inp.blur(); };
  inp.onchange = () => setTimeout(() => save(inp.value.trim()), 250);
  return inp;
}
