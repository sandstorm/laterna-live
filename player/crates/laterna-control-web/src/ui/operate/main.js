// Operate: draws every state the show sends; the keys for a keyboard.
import { $ } from "../common.js";
import { state, act, start } from "./link.js";
import { layout, layoutText, settleLayout } from "./layout.js";
import { layerOf, showLayer } from "./layers.js";
import { arranging, toggleArrange, needsBuild, builtFor } from "./view.js";
import { renderMes } from "./mes.js";
import { buildGrid, tally, sceneOrder } from "./grid.js";
import { buildArrange, drag } from "./arrange.js";
import { selected, select, syncSel, renderStrip } from "./strip.js";
import { renderBeat } from "./beat.js";
import { renderBrightness, renderController, renderFaders } from "./master.js";
import { renderKeys, renderMore } from "./more.js";
import { flyFor, closeFly } from "./flyout.js";
import "./awake.js";

function render(s) {
  syncSel(s);
  settleLayout(s);
  renderMes(s);
  const b = s.mes[s.active];
  if (!b) return;
  $("editall").hidden = !s.editor;
  // what's on air only colours buttons: the grid is rebuilt for layout changes, never for a take
  const key = [s.active, arranging, arranging ? selected : "", layerOf(b), layoutText(layout()), (b.keys ?? []).length, JSON.stringify(s.groups),
    s.entries.map((e) => e.id + (e.thumb ?? "") + (e.note ?? "") + e.restart).join("|")].join("#");
  $("arrange").hidden = !arranging;
  $("deck").hidden = $("desk").hidden = arranging;
  if (needsBuild(key) && !drag && !document.activeElement?.classList?.contains("lname")) {
    builtFor(key);
    if (arranging) buildArrange(b);
    else { buildGrid(b); $("hint").textContent = ""; }
  }
  const mixing = b.mix !== null && b.mix !== undefined;
  tally(s, b);
  renderKeys(b);
  renderBeat(s.beat);
  renderStrip(s);
  $("arrangebtn").classList.toggle("on", arranging);
  $("auto").classList.toggle("lit", mixing);
  $("autobar").style.width = mixing ? `${b.mix * 100}%` : "0";
  renderBrightness(b.brightness ?? 1);
  renderController(s.controller);
  renderFaders(s.controller);
  renderMore(s, b);
}

$("cut").onclick = () => act("cut");
$("auto").onclick = () => act("auto");
// (an on-screen keyboard pushes the page up; it stays there without this)
document.addEventListener("focusout", () => scrollTo(0, 0));
$("arrangebtn").onclick = () => { toggleArrange(); closeFly(); if (state) render(state); };

// keys, for a keyboard (or an iPad keyboard)
document.addEventListener("keydown", (ev) => {
  if (!state || ["INPUT", "SELECT"].includes(ev.target.tagName)) return;
  if (ev.key === "Escape" && flyFor) return closeFly();
  if (ev.key === "Escape" && selected) return select(null);
  if (ev.key === "PageDown" || ev.key === "PageUp") { ev.preventDefault(); return showLayer(layerOf(state.mes[state.active]) + (ev.key === "PageDown" ? 1 : -1)); }
  const k = ev.key;
  const map = { " ": "auto", c: "cut", "+": "rate+", "=": "rate+", "-": "rate-", d: "automix", s: "rescan", o: "output", f: "fullscreen" };
  if (k === "Tab") { ev.preventDefault(); const n = (state.active + 1) % state.mes.length; act("me", { me: n }); return; }
  // 1-9: the visible PVW buttons as numbered on the page
  if (/^[1-9]$/.test(k)) {
    const i = sceneOrder[+k - 1];
    if (i !== undefined) act(ev.ctrlKey || ev.metaKey ? "program" : "cue", { id: state.entries[i].id });
    ev.preventDefault();
    return;
  }
  const a = map[k.toLowerCase()];
  if (a && !ev.ctrlKey && !ev.metaKey) { ev.preventDefault(); act(a); }
});

// drop the PIN from the address bar (the cookie holds it now)
if (location.search.includes("pin=")) history.replaceState(null, "", "/");
start(render);
