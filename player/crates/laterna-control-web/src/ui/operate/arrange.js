// The arrange mode (the "arrange" button): all layers of the ME at once. A patch is dragged into a place (the others make
// room, and show it while it is dragged, as on a phone's home screen), out of one to the patches below (gone from
// there), or tapped and then a free place tapped.
import { $, el } from "../common.js";
import { state, redraw } from "./link.js";
import { layout, saveLayout, nameOf, keyRow, rowsOf, visible, columns } from "./layout.js";
import { LAYERS, colsOf, layersOf, layerOf, showLayer, groupsOf, slotIds, rowButtons } from "./layers.js";
import { rebuild } from "./view.js";
import { selected, select } from "./strip.js";
import { nameField } from "./widgets.js";

/** the patch being dragged */
export let drag = null;
/** `slots`: the columns shown now; what is in columns beyond them stays there */
function saveSlots(b, slots, cols = colsOf(b)) {
  const l = layout(), me = l.layers[b.name];
  const all = slots.map((x, k) => [...x, ...(me?.slots?.[k] ?? []).slice(x.length)]);
  saveLayout({ ...l, layers: { ...l.layers, [b.name]: { cols, slots: all, ...(me?.names && { names: me.names }) } } });
}
/** another number of columns, for this ME: every patch stays where it is. The columns past the last are only not shown */
const setCols = (b, cols) => saveSlots(b, slotIds(b), cols);
/** the patches in columns that are not shown */
const beyond = (b) => (layout().layers[b.name]?.slots ?? []).flatMap((l) => l.slice(colsOf(b))).filter((id) => id != null && state.entries.some((e) => e.id === id)).length;
function nameLayer(b, n, name) {
  const l = layout(), me = l.layers[b.name] ?? { cols: 8 };
  const names = Array.from({ length: LAYERS }, (_, k) => (k === n ? name : me.names?.[k] ?? ""));
  saveLayout({ ...l, layers: { ...l.layers, [b.name]: { ...me, names } } });
}
/** The layers with patch `id` at `to` (null: nowhere), taken from `from` (null: from the patches below). A taken place makes
 *  room: the patches from there on move up by one, as far as the nearest gap (first the one it left, in the same layer); in a
 *  full layer the last one goes to the next free place. null: no place for it. */
function placed(old, id, from, to) {
  const slots = old.map((l) => [...l]);
  if (from) slots[from.l][from.k] = null;
  if (!to) return slots;
  const l = slots[to.l];
  if (l[to.k] != null) {
    let gap = from?.l === to.l ? from.k : l.indexOf(null, to.k);
    if (gap < 0) gap = l.lastIndexOf(null, to.k);
    if (gap < 0) {
      // the layer is full
      const next = [...slots.slice(to.l + 1), ...slots.slice(0, to.l)].find((x) => x.includes(null));
      if (!next) return null;
      gap = l.length - 1;
      next[next.indexOf(null)] = l[gap];
    }
    l.splice(gap, 1);
    l.splice(to.k, 0, null);
  }
  l[to.k] = id;
  return slots;
}
function putPatch(b, id, from, to) {
  const slots = placed(slotIds(b), id, from, to);
  if (slots) saveSlots(b, slots); else redraw();
}
/** every patch in the ME's layers, group by group; one that was hidden on all of the ME's rows gets a button again */
function resetLayers(b) {
  const l = layout(), own = {};
  for (const [row, ids] of Object.entries(l.vis[b.name] ?? {})) own[row] = Object.fromEntries(Object.entries(ids).filter(([, on]) => on));
  const vis = { ...l.vis, [b.name]: own };
  for (const e of state.entries) {
    if (rowsOf(b).some((r) => visible({ ...l, vis }, b, r, e))) continue;
    for (const r of ["pvw", "pgm"]) (own[r] ??= {})[e.id] = true;
  }
  const { slots, ...rest } = l.layers[b.name] ?? {};
  // as many columns as they all need
  rest.cols = [8, 10, 12, 16].find((n) => n >= colsOf(b) && n * LAYERS >= state.entries.length) ?? 16;
  saveLayout({ ...l, vis, layers: { ...l.layers, [b.name]: rest } });
}
export function buildArrange(b) {
  const es = state.entries, ls = layersOf(b), cols = colsOf(b), box = $("arrange"), scroll = box.scrollTop, stockScroll = box.querySelector(".stock")?.scrollTop ?? 0;
  const tools = el("div", "tools"), count = el("div", "mseg");
  for (const n of [8, 10, 12, 16]) {
    const x = el("button", n === cols ? "on" : "", String(n));
    x.onclick = () => setCols(b, n);
    count.append(x);
  }
  const title = el("span", "", "layers of ");
  title.append(el("b", "", b.name));
  const more = beyond(b);
  tools.append(title, el("span", "", "columns"), count, el("span", "", more ? `${more} ${more === 1 ? "patch" : "patches"} further right not shown: more columns bring them back` : cols > 8 ? "the APC has the first 8 (blue line)" : ""));
  // the tiles there are move to their new places: new ones would flash
  const had = [...box.querySelectorAll(".tile")].filter((t) => t.dataset.id);
  const tile = (i, at) => {
    const e = es[i], here = (t) => (at ? +t.dataset.l === at.l && +t.dataset.k === at.k : t.dataset.l === undefined);
    const same = had.filter((t) => t.dataset.id === e.id && (t.dataset.l === undefined) === !at), t = same.find(here) ?? same[0] ?? el("div");
    if (same.length) had.splice(had.indexOf(t), 1);
    t.className = "tile" + (e.id === selected ? " sel" : "");
    t.style.transform = t.style.opacity = "";
    const pic = e.thumb ? `url("${e.thumb}")` : "";
    if (t.dataset.pic !== pic) t.style.backgroundImage = t.dataset.pic = pic;
    t.dataset.id = e.id;
    t.title = nameOf(e.id);
    // where it has buttons, if not just on PGM / PVW
    const l = layout(), on = ["pvw", ...rowsOf(b).filter(keyRow)].filter((r) => visible(l, b, r, e));
    const badge = on.length === 1 && on[0] === "pvw" ? "" : on.length ? on.map((r) => (r === "pvw" ? "PGM" : "K" + r.slice(3))).join(" ") : "off";
    t.replaceChildren(el("span", "", nameOf(e.id)), ...(badge ? [el("i", badge === "off" ? "off" : "", badge)] : []));
    t.onpointerdown = (ev) => dragTile(ev, b, e, at, t);
    return t;
  };
  const rows = ls.map((l, n) => {
    const r = el("div", "lrow");
    r.style.gridTemplateColumns = `34px minmax(90px, 1.4fr) repeat(${cols}, minmax(0, 1fr))`;
    const go = el("button", n === layerOf(b) ? "on" : "", String(n + 1));
    go.title = "show this layer";
    go.onclick = () => showLayer(n);
    r.append(go, nameField("lname", layout().layers[b.name]?.names?.[n] ?? "", groupsOf(l) || "name", (v) => nameLayer(b, n, v)));
    l.forEach((i, k) => {
      let t;
      if (i != null) t = tile(i, { l: n, k });
      else {
        t = el("div", "tile free");
        t.onclick = () => { if (selected) putPatch(b, selected, null, { l: n, k }); };
      }
      t.dataset.l = n;
      t.dataset.k = k;
      if (k === 7 && cols > 8) t.classList.add("apcend");
      r.append(t);
    });
    return r;
  });
  const stock = el("div", "stock"), used = new Set(ls.flat());
  (state.groups ?? []).forEach((g, gi) => {
    const of = columns(gi);
    if (!of.length) return;
    stock.append(el("h5", "", g.name));
    for (const i of of) { const t = tile(i, null); t.classList.toggle("placed", used.has(i)); stock.append(t); }
  });
  const picked = es.find((e) => e.id === selected);
  if (picked) {
    const on = el("div", "rowsof");
    on.append(el("b", "", nameOf(picked.id)), ...rowButtons(b, picked));
    tools.append(on);
  }
  // (asks once more: an arrangement made by hand is gone after it)
  const reset = el("button", "resetall", "RESET");
  reset.append(el("small", "", "put ALL patches into the layers"));
  reset.onclick = () => {
    if (reset.classList.contains("sure")) return resetLayers(b);
    reset.classList.add("sure");
    reset.replaceChildren("REALLY RESET?", el("small", "", `the layers of ${b.name} are arranged anew, group by group`));
    setTimeout(() => { if (reset.isConnected) buildArrange(b); }, 4000);
  };
  const gallery = el("div", "gallery");
  gallery.append(stock, reset);
  box.replaceChildren(tools, ...rows, gallery);
  box.scrollTop = scroll;
  stock.scrollTop = stockScroll;
}
function dragTile(ev, b, e, from, tile) {
  ev.preventDefault();
  const x0 = ev.clientX, y0 = ev.clientY, r = tile.getBoundingClientRect(), box = $("arrange");
  const old = slotIds(b), stock = box.querySelector(".stock");
  // the places as they are now: the patches move about while one is dragged, the places do not
  const cells = [...box.querySelectorAll(".lrow .tile")].map((t) => ({ t, l: +t.dataset.l, k: +t.dataset.k, r: t.getBoundingClientRect() }));
  const cell = (l, k) => cells.find((c) => c.l === l && c.k === k);
  const top0 = box.scrollTop, scrolled = () => box.scrollTop - top0;
  let ghost = null, hole = null, to; // to: a place, null (out), undefined (nowhere: as it was)
  drag = { id: e.id };
  const target = (m) => {
    const y = m.clientY + scrolled(), first = cells[0].r, last = cells.at(-1).r;
    if (y >= first.top - 8 && y <= last.bottom + 4 && m.clientX >= first.left - 8 && m.clientX <= last.right + 8) {
      const d = (c) => Math.hypot(m.clientX - (c.r.left + c.r.right) / 2, 3 * (y - (c.r.top + c.r.bottom) / 2));
      const c = cells.reduce((a, c) => (d(c) < d(a) ? c : a));
      return { l: c.l, k: c.k };
    }
    const s = stock.getBoundingClientRect();
    return from && m.clientX >= s.left && m.clientX <= s.right && m.clientY >= s.top && m.clientY <= s.bottom ? null : undefined;
  };
  /** shows what a drop here would make of it */
  const preview = () => {
    const now = to === undefined ? old : placed(old, e.id, from, to);
    stock.classList.toggle("over", to === null);
    hole.hidden = !to || !now;
    if (to) {
      const c = cell(to.l, to.k).r;
      Object.assign(hole.style, { left: c.left + "px", top: c.top - scrolled() + "px", width: c.width + "px", height: c.height + "px" });
    }
    // the places a patch has now (it may be on several layers: each one to its nearest, the same place first)
    const free = [];
    (now ?? old).forEach((l, n) => l.forEach((id, k) => { if (id != null && !(to && now && n === to.l && k === to.k)) free.push({ id, l: n, k }); }));
    const take = (id, c) => {
      const at = free.map((p, i) => [p, i]).filter(([p]) => p.id === id)
        .sort(([p], [q]) => Math.abs(p.l - c.l) * 100 + Math.abs(p.k - c.k) - Math.abs(q.l - c.l) * 100 - Math.abs(q.k - c.k))[0];
      return at ? free.splice(at[1], 1)[0] : null;
    };
    for (const c of cells) {
      const id = old[c.l][c.k];
      if (id == null) continue;
      if (from && c.l === from.l && c.k === from.k) { c.t.style.opacity = to === undefined ? "" : "0"; continue; }
      const p = take(id, c), n = p && cell(p.l, p.k).r;
      c.t.style.transform = n ? `translate(${n.left - c.r.left}px, ${n.top - c.r.top}px)` : "";
    }
  };
  const move = (m) => {
    if (!ghost) {
      if (Math.hypot(m.clientX - x0, m.clientY - y0) < 8) return;
      ghost = tile.cloneNode(true);
      ghost.classList.add("ghost");
      ghost.style.width = r.width + "px";
      hole = el("div", "hole");
      hole.hidden = true;
      document.body.append(hole, ghost);
      document.body.classList.add("dragging");
    }
    ghost.style.left = m.clientX - (x0 - r.left) + "px";
    ghost.style.top = m.clientY - (y0 - r.top) + "px";
    const t = target(m);
    if (JSON.stringify(t) === JSON.stringify(to)) return;
    to = t;
    preview();
  };
  const end = (m) => {
    for (const [n, h] of [["pointermove", move], ["pointerup", end], ["pointercancel", end]]) document.removeEventListener(n, h);
    document.body.classList.remove("dragging");
    stock.classList.remove("over");
    drag = null;
    rebuild();
    if (!ghost) { if (m.type === "pointerup") select(e.id); else redraw(); return; }
    ghost.remove();
    hole.remove();
    if (m.type === "pointerup" && to !== undefined) putPatch(b, e.id, from, to);
    else redraw();
  };
  for (const [n, h] of [["pointermove", move], ["pointerup", end], ["pointercancel", end]]) document.addEventListener(n, h);
}
