// The grid: the layer's columns with the rows of the APC (the layers, SEL, KEY 1..n, PGM, PVW); what is on air colours it.
import { $, el } from "../common.js";
import { state, act } from "./link.js";
import { layout, nameOf, keyRow, rowsOf, rowLabel, visible } from "./layout.js";
import { LAYERS, colsOf, layersOf, layerOf, showLayer, layerName } from "./layers.js";
import { arranging } from "./view.js";
import { selected, select } from "./strip.js";
import { showCost } from "./health.js";

/** a press on a patch's button (PVW, PGM, key) selects it: the SEL strip shows its controls, opening if closed */
function follow(id) {
  if (selected !== id) select(id);
}

function sourceButton(e, i, row, num) {
  const d = el("button", "src " + (keyRow(row) ? "key" : row));
  if (e.thumb && row === "pvw") { d.style.backgroundImage = `url("${e.thumb}")`; d.classList.add("thumb"); }
  const top = el("span", "num");
  if (num !== undefined) top.append(row === "pgm" ? `⌃${num}` : `${num}`);
  if (e.note) { const n = el("span", "note"); n.title = e.note; top.append(n); }
  const cap = layout().cap[e.id];
  if (cap) top.append(el("span", "capb", `${cap.fps}/s${cap.blend ? " ⇢" : ""}`));
  const sc = layout().scale[e.id];
  if (sc) top.append(el("span", "capb", sc.div === 2 ? "½" : "¼"));
  // its picture and name are on PVW, the name on the keys too; PGM, right above PVW, is plain
  d.title = nameOf(e.id);
  d.append(top, ...(row !== "pgm" ? [el("span", "label", nameOf(e.id))] : []), el("span", "ms"), costBar());
  if (keyRow(row) && !arranging) {
    const k = +row.slice(3) - 1;
    const h = el("div", "halves");
    const left = el("span", "arm"), right = el("span", "go");
    left.onclick = (ev) => { ev.stopPropagation(); act("keyarm", { key: k, id: e.id }); follow(e.id); };
    right.onclick = (ev) => { ev.stopPropagation(); act("keyauto", { key: k }); follow(e.id); };
    h.append(left, right);
    d.append(h);
  }
  d.dataset.id = e.id;
  d.dataset.row = row;
  d.onclick = () => {
    if (keyRow(row)) act("keyarm", { key: +row.slice(3) - 1, id: e.id });
    else act(row === "pgm" ? "program" : "cue", { id: e.id });
    follow(e.id);
  };
  return d;
}

function costBar() {
  const c = el("div", "cost");
  c.append(el("span"));
  return c;
}

/** the visible PVW buttons of the layer, in order (keys 1-9) */
export let sceneOrder = [];
/** the layer's columns: the layers, SEL, KEY 1..n, PGM, PVW (the rows of the APC) */
export function buildGrid(b) {
  const l = layout(), es = state.entries, rows = rowsOf(b), ls = layersOf(b), now = layerOf(b), cols = colsOf(b), all = ls[now];
  const scroll = document.querySelector(".gridwrap")?.scrollLeft ?? 0;
  const g = el("div", "grid");
  g.style.gridTemplateColumns = `repeat(${cols}, minmax(0, 1fr))`;
  g.style.minWidth = `${cols * 78 - 6}px`;
  $("strip").style.setProperty("--cols", cols);
  const tracks = ["34px", "5px", "42px"], labels = [el("div", "rl", "LAYER"), el("div", "rule"), el("div", "rl sel", "SEL")], cells = [];
  for (let k = 0; k < cols; k++) {
    if (k >= LAYERS) { cells.push(el("div")); continue; }
    const name = layerName(b, k, ls[k]);
    const bt = el("button", "layb" + (k === now ? " on" : "") + (name ? "" : " none"), String(k + 1));
    if (name) bt.append(el("small", "", name));
    bt.title = name;
    bt.onclick = () => showLayer(k);
    cells.push(bt);
  }
  cells.push(el("div", "rule all"));
  for (const i of all) {
    if (i == null) { cells.push(el("div")); continue; }
    const id = es[i].id, bt = el("button", "selb", "SEL");
    bt.title = nameOf(id);
    bt.dataset.sel = id;
    bt.onclick = () => select(selected === id ? null : id);
    cells.push(bt);
  }
  // numbers 1-9: the visible PVW buttons of the layer
  sceneOrder = all.filter((i) => i != null && visible(l, b, "pvw", es[i]));
  for (const row of rows) {
    if (row === "pgm" && rows[0] !== "pgm") {
      for (let k = 0; k < cols; k++) cells.push(el("div", "rowgap"));
      labels.push(el("div", "rowgap"));
      tracks.push("4px");
    }
    labels.push(el("div", "rl", rowLabel(row)));
    tracks.push(keyRow(row) ? "48px" : "76px");
    for (const i of all) {
      const cell = el("div", "cell");
      if (i == null || !visible(l, b, row, es[i])) cell.append(el("div", "empty"));
      else {
        const n = sceneOrder.indexOf(i) + 1;
        cell.append(sourceButton(es[i], i, row, !keyRow(row) && n > 0 && n <= 9 ? n : undefined));
      }
      cells.push(cell);
    }
  }
  g.replaceChildren(...cells);
  g.style.gridTemplateRows = $("labels").style.gridTemplateRows = tracks.join(" ");
  $("labels").replaceChildren(...labels);
  const gw = el("div", "gridwrap");
  gw.append(g);
  swipes(gw);
  $("grid").replaceChildren(gw);
  gw.scrollLeft = scroll;
}

/** a swipe over the columns: the next layer (where they all fit; else it scrolls) */
function swipes(gw) {
  let from = null;
  gw.addEventListener("touchstart", (ev) => { const t = ev.touches[0]; from = ev.touches.length === 1 && gw.scrollWidth <= gw.clientWidth + 2 ? { x: t.clientX, y: t.clientY } : null; }, { passive: true });
  gw.addEventListener("touchend", (ev) => {
    if (!from) return;
    const t = ev.changedTouches[0], dx = t.clientX - from.x, dy = t.clientY - from.y;
    from = null;
    if (Math.abs(dx) < 80 || Math.abs(dx) < 2 * Math.abs(dy)) return;
    ev.preventDefault(); // no press of the button it began on
    showLayer(layerOf(state.mes[state.active]) + (dx < 0 ? 1 : -1));
  });
}

/** what is on air and next: the buttons' colours (the grid is rebuilt for layout changes, never for a take) */
export function tally(s, b) {
  const mixing = b.mix !== null && b.mix !== undefined;
  const byId = new Map(s.entries.map((e) => [e.id, e]));
  const periodMs = b.timing?.periodMs ?? 1000 / 50;
  const caps = layout().cap;
  for (const d of $("grid").querySelectorAll(".src")) {
    const row = d.dataset.row, id = d.dataset.id;
    showCost(d, byId.get(id), periodMs, caps[id]);
    if (row === "pgm") d.classList.toggle("on", id === b.pgm?.name);
    else if (row === "pvw") {
      d.classList.toggle("on", id === b.pvw?.name);
      d.classList.toggle("mixing", mixing);
    } else {
      const k = b.keys[+row.slice(3) - 1];
      // armed or on air: the key's current source (yellow, two halves); disarmed and off air it is a plain button again
      const cur = k?.src === id && (k.tie || k.on || k.level > 0), air = cur && k.level > 0;
      d.classList.toggle("on", cur);
      d.classList.toggle("air", air);
      d.classList.toggle("armed", cur && k.tie);
      const h = d.querySelector(".halves");
      if (h && cur) {
        // [secondary | primary]: armed: disarm | fade in now (TO PGM); on air: off with the take | fade out now (OFF)
        h.children[0].textContent = k.tie ? "✕ disarm" : "off with take";
        h.children[1].textContent = air ? "OFF" : "TO PGM";
        h.children[0].dataset.short = k.tie ? "✕" : "take";
        h.children[1].dataset.short = air ? "OFF" : "PGM";
      }
    }
  }
}
