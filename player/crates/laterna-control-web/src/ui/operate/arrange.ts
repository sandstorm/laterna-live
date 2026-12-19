// The arrange mode (the "arrange" button): all banks of the ME at once. A scene is dragged into a place (the others make
// room, and show it while it is dragged, as on a phone's home screen), out of one to the scenes below (gone from
// there), or tapped and then a free place tapped. Drawn whole and morphed into the page: the tiles stay where they
// are (no flashing pictures), and so do the scroll positions.
import { byId, html, classes, morphChildren } from "../common.ts";
import type { Me, Scene } from "../types.ts";
import { currentState, redraw } from "./link.ts";
import { layout, saveLayout, nameOf, isKeyRow, rowsOf, visible, columns } from "./layout.ts";
import { BANKS, columnsOf, banksOf, bankOf, showBank, groupsOf, slotIds, rowButtons } from "./banks.ts";
import { rebuild } from "./view.ts";
import { selected, select } from "./strip.ts";
import { nameField } from "./widgets.ts";

/** a place in the banks: bank `bank`, column `column` */
interface Place {
  bank: number;
  column: number;
}
type Slots = (string | null)[][];

/** the column counts arrange offers */
const COLUMN_COUNTS = [8, 10, 12, 16];

/** the scene being dragged */
export let drag: { id: string } | null = null;
/** RESET was tapped once: a second tap resets (for a few seconds) */
let resetAsked = false;

// ---- changes of the layout ---------------------------------------------------------------------------------------

/** The ME's banks from now on; `slots`: the columns shown now (what is in columns beyond them stays there). */
function saveSlots(me: Me, slots: Slots, cols = columnsOf(me)): void {
  const l = layout();
  const own = l.banks[me.name];
  const all = slots.map((bank, k) => [...bank, ...(own?.slots?.[k] ?? []).slice(bank.length)]);
  saveLayout({ ...l, banks: { ...l.banks, [me.name]: { cols, slots: all, ...(own?.names && { names: own.names }) } } });
}

/** Another number of columns, for this ME: every scene stays where it is. The columns past the last are only not
 *  shown. */
function setColumns(me: Me, cols: number): void {
  saveSlots(me, slotIds(me), cols);
}

/** How many scenes are in columns that are not shown. */
function scenesBeyond(me: Me): number {
  const entries = currentState().entries;
  const own = layout().banks[me.name]?.slots ?? [];
  return own
    .flatMap((bank) => bank.slice(columnsOf(me)))
    .filter((id) => id !== null && entries.some((e) => e.id === id)).length;
}

function nameBank(me: Me, n: number, name: string): void {
  const l = layout();
  const own = l.banks[me.name] ?? { cols: 8 };
  const names = Array.from({ length: BANKS }, (_, k) => (k === n ? name : (own.names?.[k] ?? "")));
  saveLayout({ ...l, banks: { ...l.banks, [me.name]: { ...own, names } } });
}

/** The banks with scene `id` at `to` (null: nowhere), taken from `from` (null: from the scenes below). A taken place
 *  makes room: the scenes from there on move up by one, as far as the nearest gap (first the one it left, in the same
 *  bank); in a full bank the last one goes to the next free place. null: no place for it. */
function placed(old: Slots, id: string, from: Place | null, to: Place | null): Slots | null {
  const slots = old.map((bank) => [...bank]);
  if (from) slots[from.bank][from.column] = null;
  if (!to) return slots;
  const bank = slots[to.bank];
  if (bank[to.column] !== null) {
    let gap = from?.bank === to.bank ? from.column : bank.indexOf(null, to.column);
    if (gap < 0) gap = bank.lastIndexOf(null, to.column);
    if (gap < 0) {
      // the bank is full: its last one goes to the next bank with room
      const next = [...slots.slice(to.bank + 1), ...slots.slice(0, to.bank)].find((b) => b.includes(null));
      if (!next) return null;
      gap = bank.length - 1;
      next[next.indexOf(null)] = bank[gap];
    }
    bank.splice(gap, 1);
    bank.splice(to.column, 0, null);
  }
  bank[to.column] = id;
  return slots;
}

/** Puts scene `id` from `from` to `to` (see `placed`); where there is no place, nothing changes. */
function putScene(me: Me, id: string, from: Place | null, to: Place | null): void {
  const slots = placed(slotIds(me), id, from, to);
  if (slots) saveSlots(me, slots);
  else redraw();
}

/** Every scene into the ME's banks, group by group; one that was hidden on all of the ME's rows gets a button again. */
function resetBanks(me: Me): void {
  const l = layout();
  const entries = currentState().entries;
  // the ME's own visibility, only what it shows
  const own: Record<string, Record<string, boolean>> = {};
  for (const [row, ids] of Object.entries(l.vis[me.name] ?? {})) own[row] = Object.fromEntries(Object.entries(ids).filter(([, on]) => on));
  const vis = { ...l.vis, [me.name]: own };
  for (const e of entries) {
    if (rowsOf(me).some((row) => visible({ ...l, vis }, me, row, e))) continue;
    for (const row of ["pvw", "pgm"]) (own[row] ??= {})[e.id] = true;
  }
  const { slots: _dropped, ...rest } = l.banks[me.name] ?? {};
  // as many columns as they all need
  rest.cols = COLUMN_COUNTS.find((n) => n >= columnsOf(me) && n * BANKS >= entries.length) ?? 16;
  saveLayout({ ...l, vis, banks: { ...l.banks, [me.name]: rest } });
}

/** RESET asks once more first (an arrangement made by hand is gone after it). */
function pressReset(me: Me): void {
  if (resetAsked) {
    resetBanks(me);
    return;
  }
  resetAsked = true;
  buildArrange(me);
  setTimeout(() => {
    resetAsked = false;
    if (!byId("arrange").hidden) buildArrange(me);
  }, 4000);
}

// ---- the view ----------------------------------------------------------------------------------------------------

/** The line above the banks: the ME, the column count, what the columns hide; the selected scene's rows. */
function tools(me: Me): HTMLElement {
  const cols = columnsOf(me);
  const beyond = scenesBeyond(me);
  let note = "";
  if (beyond) note = `${beyond} ${beyond === 1 ? "patch" : "patches"} further right not shown: more columns bring them back`;
  else if (cols > 8) note = "the APC has the first 8 (blue line)";
  const picked = currentState().entries.find((e) => e.id === selected);
  return html`<div class="tools">
    <span>banks of <b>${me.name}</b></span>
    <span>columns</span>
    <div class="mseg">${COLUMN_COUNTS.map((n) => html`<button class=${n === cols ? "on" : null} onclick=${() => setColumns(me, n)}>${n}</button>`)}</div>
    <span>${note}</span>
    ${picked ? html`<div class="rowsof"><b>${nameOf(picked.id)}</b>${rowButtons(me, picked)}</div>` : null}
  </div>`;
}

/** Where a scene has buttons, if not just on PGM / PVW: "PGM K1", "K2", "off". */
function rowsBadge(me: Me, e: Scene): string {
  const l = layout();
  const on = ["pvw", ...rowsOf(me).filter(isKeyRow)].filter((row) => visible(l, me, row, e));
  if (on.length === 1 && on[0] === "pvw") return "";
  if (!on.length) return "off";
  return on.map((row) => (row === "pvw" ? "PGM" : "K" + row.slice(3))).join(" ");
}

/** A scene's tile: in a bank at `at`, or (null) among the scenes below. */
function tile(me: Me, e: Scene, at: Place | null, extra: string | false = false): HTMLElement {
  const badge = rowsBadge(me, e);
  const picture = e.thumb ? `background-image: url("${e.thumb}");` : null;
  return html`<div class=${classes("tile", e.id === selected && "sel", extra)} style=${picture} data-id=${e.id} title=${nameOf(e.id)}
      data-l=${at?.bank ?? null} data-k=${at?.column ?? null} onpointerdown=${(ev: PointerEvent) => dragTile(ev, me, e, at)}>
    <span>${nameOf(e.id)}</span>
    ${badge ? html`<i class=${badge === "off" ? "off" : null}>${badge}</i>` : null}
  </div>`;
}

/** A free place in a bank: tapped, the selected scene goes there. */
function freePlace(me: Me, at: Place, extra: string | false): HTMLElement {
  const put = () => {
    if (selected) putScene(me, selected, null, at);
  };
  return html`<div class=${classes("tile free", extra)} data-l=${at.bank} data-k=${at.column} onclick=${put}></div>`;
}

/** A bank's row: show it, its name, its places. */
function bankRow(me: Me, bank: (number | null)[], n: number): HTMLElement {
  const entries = currentState().entries;
  const cols = columnsOf(me);
  const name = nameField("bname", layout().banks[me.name]?.names?.[n] ?? "", groupsOf(bank) || "name", (v) => nameBank(me, n, v));
  const places = bank.map((i, column) => {
    const at = { bank: n, column };
    const apcEnd = column === 7 && cols > 8 && "apcend";
    return i !== null ? tile(me, entries[i], at, apcEnd) : freePlace(me, at, apcEnd);
  });
  return html`<div class="lrow" style=${{ gridTemplateColumns: `34px minmax(90px, 1.4fr) repeat(${cols}, minmax(0, 1fr))` }}>
    <button class=${n === bankOf(me) ? "on" : null} title="show this bank" onclick=${() => showBank(n)}>${n + 1}</button>
    ${name}
    ${places}
  </div>`;
}

/** The scenes below, group by group (those in a bank dimmed), and RESET. */
function gallery(me: Me, inBanks: Set<number | null>): HTMLElement {
  const { entries, groups } = currentState();
  const stock = (groups ?? []).flatMap((group, g) => {
    const of = columns(g);
    if (!of.length) return [];
    return [html`<h5>${group.name}</h5>`, ...of.map((i) => tile(me, entries[i], null, inBanks.has(i) && "placed"))];
  });
  const reset = resetAsked
    ? html`<button class="resetall sure" onclick=${() => pressReset(me)}>REALLY RESET?<small>the banks of ${me.name} are arranged anew, group by group</small></button>`
    : html`<button class="resetall" onclick=${() => pressReset(me)}>RESET<small>put ALL patches into the banks</small></button>`;
  return html`<div class="gallery"><div class="stock">${stock}</div>${reset}</div>`;
}

/** Draws arrange for ME `me`: the tools, every bank, the scenes below. */
export function buildArrange(me: Me): void {
  const banks = banksOf(me);
  const rows = banks.map((bank, n) => bankRow(me, bank, n));
  morphChildren(byId("arrange"), [tools(me), ...rows, gallery(me, new Set(banks.flat()))]);
}

// ---- dragging ----------------------------------------------------------------------------------------------------

/** a bank's place on the page as it was when the drag began (the tiles move about while one is dragged, the places
 *  do not) */
interface PlaceOnPage extends Place {
  tile: HTMLElement;
  rect: DOMRect;
}

/** Drags scene `e`'s tile from `from` (null: the scenes below); a tap without moving selects it. */
function dragTile(ev: PointerEvent, me: Me, e: Scene, from: Place | null): void {
  ev.preventDefault();
  const dragged = ev.currentTarget as HTMLElement;
  const start = { x: ev.clientX, y: ev.clientY };
  const startRect = dragged.getBoundingClientRect();
  const box = byId("arrange");
  const stock = box.querySelector<HTMLElement>(".stock")!;
  const old = slotIds(me);
  const places: PlaceOnPage[] = [...box.querySelectorAll<HTMLElement>(".lrow .tile")].map((t) => ({
    tile: t,
    bank: Number(t.dataset.l),
    column: Number(t.dataset.k),
    rect: t.getBoundingClientRect(),
  }));
  const placeAt = (p: Place) => places.find((c) => c.bank === p.bank && c.column === p.column)!;
  const scrollTop = box.scrollTop;
  const scrolled = () => box.scrollTop - scrollTop;
  let ghost: HTMLElement | null = null;
  let hole: HTMLElement | null = null;
  /** where a drop goes: a place, null (out, to the scenes below), undefined (nowhere: as it was) */
  let to: Place | null | undefined;
  drag = { id: e.id };

  /** the place under the pointer, the scenes below, or nowhere */
  const target = (m: PointerEvent): Place | null | undefined => {
    const y = m.clientY + scrolled();
    const first = places[0].rect;
    const last = places.at(-1)!.rect;
    if (y >= first.top - 8 && y <= last.bottom + 4 && m.clientX >= first.left - 8 && m.clientX <= last.right + 8) {
      // the nearest place, rows counting thrice
      const distance = (c: PlaceOnPage) => Math.hypot(m.clientX - (c.rect.left + c.rect.right) / 2, 3 * (y - (c.rect.top + c.rect.bottom) / 2));
      const nearest = places.reduce((a, c) => (distance(c) < distance(a) ? c : a));
      return { bank: nearest.bank, column: nearest.column };
    }
    const s = stock.getBoundingClientRect();
    const overStock = m.clientX >= s.left && m.clientX <= s.right && m.clientY >= s.top && m.clientY <= s.bottom;
    return from && overStock ? null : undefined;
  };

  /** Shows what a drop here would make of it: the hole where it goes, every other tile moved to its place. */
  const preview = () => {
    const now = to === undefined ? old : placed(old, e.id, from, to);
    stock.classList.toggle("over", to === null);
    hole!.hidden = !to || !now;
    if (to) {
      const r = placeAt(to).rect;
      Object.assign(hole!.style, { left: r.left + "px", top: r.top - scrolled() + "px", width: r.width + "px", height: r.height + "px" });
    }
    // the places scenes have now (one may be in several banks: each to its nearest, the same place first)
    const free: { id: string; bank: number; column: number }[] = [];
    (now ?? old).forEach((bank, n) =>
      bank.forEach((id, column) => {
        const isTheDrop = to && now && n === to.bank && column === to.column;
        if (id !== null && !isTheDrop) free.push({ id, bank: n, column });
      }),
    );
    const takeNearest = (id: string, p: Place) => {
      const distance = (q: Place) => Math.abs(q.bank - p.bank) * 100 + Math.abs(q.column - p.column);
      const candidates = free.filter((q) => q.id === id).sort((a, b) => distance(a) - distance(b));
      if (!candidates.length) return null;
      free.splice(free.indexOf(candidates[0]), 1);
      return candidates[0];
    };
    for (const p of places) {
      const id = old[p.bank][p.column];
      if (id === null) continue;
      if (from && p.bank === from.bank && p.column === from.column) {
        p.tile.style.opacity = to === undefined ? "" : "0";
        continue;
      }
      const goesTo = takeNearest(id, p);
      const r = goesTo && placeAt(goesTo).rect;
      p.tile.style.transform = r ? `translate(${r.left - p.rect.left}px, ${r.top - p.rect.top}px)` : "";
    }
  };

  const move = (m: PointerEvent) => {
    if (!ghost) {
      if (Math.hypot(m.clientX - start.x, m.clientY - start.y) < 8) return;
      ghost = dragged.cloneNode(true) as HTMLElement;
      ghost.classList.add("ghost");
      ghost.style.width = startRect.width + "px";
      hole = html`<div class="hole" hidden></div>`;
      document.body.append(hole, ghost);
      document.body.classList.add("dragging");
    }
    ghost.style.left = m.clientX - (start.x - startRect.left) + "px";
    ghost.style.top = m.clientY - (start.y - startRect.top) + "px";
    const now = target(m);
    if (JSON.stringify(now) === JSON.stringify(to)) return;
    to = now;
    preview();
  };
  const end = (m: PointerEvent) => {
    document.removeEventListener("pointermove", move);
    document.removeEventListener("pointerup", end);
    document.removeEventListener("pointercancel", end);
    document.body.classList.remove("dragging");
    stock.classList.remove("over");
    drag = null;
    rebuild();
    if (!ghost) {
      // a tap: selects it
      if (m.type === "pointerup") select(e.id);
      else redraw();
      return;
    }
    ghost.remove();
    hole!.remove();
    if (m.type === "pointerup" && to !== undefined) putScene(me, e.id, from, to);
    else redraw();
  };
  document.addEventListener("pointermove", move);
  document.addEventListener("pointerup", end);
  document.addEventListener("pointercancel", end);
}
