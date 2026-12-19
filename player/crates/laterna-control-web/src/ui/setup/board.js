// The board: MEs with their feeds at the left, outputs at the right, wires between; the show's frame rate above.
import { $, el } from "../common.js";
import { info, draft, sel, undo, sending, showFps, changes, send, oldWire, takeStatus, title } from "./state.js";
import { meCard, outCard, addButtons } from "./cards.js";
import { openMe } from "./me.js";

function drawFps() {
  const now = showFps.draft, all = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];
  if (!all.includes(now)) all.push(now);
  $("fps").replaceChildren(...all.sort((a, b) => a - b).map((f) => new Option(`${f} fps`, f, false, f === now)));
}

export function drawWires() {
  const svg = $("wires");
  const box = $("board").getBoundingClientRect();
  svg.replaceChildren();
  // the grey ones first: they lie under the others
  const wires = [];
  for (const o of document.querySelectorAll(".out")) {
    const r = draft[+o.dataset.i], was = oldWire(r);
    if (was) wires.unshift([o, was, true]);
    if (r.on) wires.push([o, r, false]);
  }
  for (const [o, r, old] of wires) {
    const f = document.querySelector(`.feed[data-me="${CSS.escape(r.me)}"][data-feed="${r.feed}"]`);
    if (!f) continue;
    const a = f.getBoundingClientRect(), b = o.getBoundingClientRect();
    const color = old ? "#777" : getComputedStyle(o).getPropertyValue("--mec");
    const x1 = a.right - box.left, y1 = a.top + a.height / 2 - box.top;
    const x2 = b.left - box.left, y2 = b.top + 24 - box.top;
    const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
    const dx = Math.max(40, (x2 - x1) / 2);
    p.setAttribute("d", `M${x1},${y1} C${x1 + dx},${y1} ${x2 - dx},${y2} ${x2},${y2}`);
    p.setAttribute("fill", "none");
    p.setAttribute("stroke", color);
    p.setAttribute("stroke-width", old ? "2" : sel === +o.dataset.i ? "4" : "2.5");
    if (old) p.setAttribute("opacity", "0.6");
    if (old || !r.ftb) p.setAttribute("stroke-dasharray", old ? "3 5" : "6 5");
    svg.append(p);
    const dot = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    dot.setAttribute("cx", x2); dot.setAttribute("cy", y2); dot.setAttribute("r", 4);
    dot.setAttribute("fill", color);
    svg.append(dot);
  }
}

// A menu that is open stays open: drawing the cards again would close it, so that waits until it is closed.
let menuAt = 0, stale = false; // when it was opened (0: none is)
function menuClosed() {
  menuAt = 0;
  if (stale) setTimeout(() => { if (stale && !menuAt) render(); }, 300);
}
document.addEventListener("pointerdown", (ev) => { if (ev.target.tagName === "SELECT") menuAt = Date.now(); else menuClosed(); }, true);
document.addEventListener("keydown", (ev) => { if (ev.target.tagName === "SELECT" && ev.key !== "Tab" && ev.key !== "Escape") menuAt = Date.now(); }, true);
document.addEventListener("change", menuClosed, true);
document.addEventListener("focusout", menuClosed, true);
// (the page hears of the pointer only once the menu is gone)
document.addEventListener("pointermove", () => { if (menuAt && Date.now() - menuAt > 500) menuClosed(); }, true);

export function render() {
  if (!info) return;
  if (menuAt) { stale = true; return; }
  stale = false;
  drawFps();
  $("mes").replaceChildren(...info.mes.map(meCard));
  if (info.show) { const b = el("button", "", "+ ME"); b.id = "addme"; b.onclick = () => openMe(null); $("mes").append(b); }
  // windows first per ME, then the rest as listed
  const order = draft.map((r, i) => i).sort((a, b) => (draft[b].window ? 1 : 0) - (draft[a].window ? 1 : 0) || a - b);
  $("outs").replaceChildren(...order.map((i) => outCard(draft[i], i)));
  addButtons();
  if (!sending && changes().length) send();
  const last = undo.at(-1);
  $("undo").disabled = !last;
  $("undo").textContent = undo.length > 1 ? `undo (${undo.length})` : "undo";
  const said = takeStatus();
  $("msg").textContent = sel !== null ? `now tap the feed for ${title(draft[sel])[1]}` : said || (last ? last.what : info.saves ? "every change is live at once and saved in show.json" : "every change is live at once (no show.json: until the switcher quits)");
  requestAnimationFrame(drawWires);
}
