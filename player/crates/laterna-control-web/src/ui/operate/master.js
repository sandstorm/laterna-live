// The ME's brightness (the fader at the strip's right) and the APC: which ME and layer it plays, where its faders are.
import { $, el } from "../common.js";
import { act } from "./link.js";
import { selected } from "./strip.js";
import { fader } from "./widgets.js";

// the ME's brightness: sent while dragging (at most every 50 ms), the show's value shown otherwise
let brightDrag = false, brightNow = 1, brightSent = 0, brightTimer = null;
const bright = fader(0, 1, 1, (v) => {
  brightNow = v;
  renderBrightness(v);
  clearTimeout(brightTimer);
  const push = () => { brightSent = Date.now(); act("brightness", { value: brightNow }); };
  const wait = 50 - (Date.now() - brightSent);
  if (wait <= 0) push();
  else brightTimer = setTimeout(push, wait);
}, (on) => { brightDrag = on; });
$("master").append(bright, el("span", "fn"));
export function renderBrightness(v) {
  const shown = brightDrag ? brightNow : v;
  if (!brightDrag) bright.show(v);
  $("brightval").textContent = `${Math.round(shown * 100)}%`;
  $("master").classList.toggle("low", shown < 0.995);
}

export function renderController(c) {
  $("apc").hidden = !c?.device;
  if (c?.device) $("apcinfo").textContent = `· ${c.me} · layer ${c.layer}`;
}
/** the APC's faders 1 to 8 on the strip: the SEL patch's first sliders and colours, in order; the last one is the brightness */
export function renderFaders(c) {
  const mark = (box, f, n) => {
    const hw = box.querySelector(".hw"), fn = box.querySelector(".fn");
    // (it has the value: the cap is where it is)
    hw.hidden = f?.hw == null || f.caught;
    hw.style.setProperty("--hw", f?.hw ?? 0);
    fn.textContent = f ? `fader ${n}` : "";
    fn.classList.toggle("caught", !!f?.caught);
  };
  const on = c?.device && c.sel === selected;
  [...$("strip").querySelectorAll(".vert")].forEach((d, k) => mark(d, on && k < 8 ? c.faders[k] : null, k + 1));
  mark($("master"), c?.device ? c.faders[8] : null, 9);
}
