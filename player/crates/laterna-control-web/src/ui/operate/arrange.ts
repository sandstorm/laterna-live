// The arrange mode (the "arrange" button): all banks of the ME at once. A scene is dragged into a place (the others make
// room, and show it while it is dragged, as on a phone's home screen), out of one to the scenes below (gone from
// there), or tapped and then a free place tapped. Drawn whole and morphed into the page: the tiles stay where they
// are (no flashing pictures), and so do the scroll positions.
import { byId, html, classes, morphChildren } from "../common.ts";
import type { Me, Scene } from "../generated/index.ts";
import { currentState } from "./link.ts";
import { arrangement, nameOf, isDskRow, rowsOf, visible, columns } from "./arrangement.ts";
import { columnsOf, banksOf, bankOf, showBank, groupsOf, rowButtons } from "./banks.ts";
import { selected } from "./selection.ts";
import { ui } from "./ui.ts";
import { nameField } from "./widgets.ts";
import { type Place, COLUMN_COUNTS, setColumns, scenesBeyond, nameBank, putScene, pressReset } from "./slots.ts";
import { dragTile } from "./arrange-drag.ts";

/** The line above the banks: the ME, the column count, what the columns hide; the selected scene's rows. */
function tools(me: Me): HTMLElement {
  const cols = columnsOf(me);
  const beyond = scenesBeyond(me);
  let note = "";
  if (beyond) note = `${beyond} ${beyond === 1 ? "patch" : "patches"} further right not shown: more columns bring them back`;
  else if (cols > 8) note = "the APC has the first 8 (blue line)";
  const picked = currentState().scenes.find((scene) => scene.id === selected());
  return html`<div class="tools">
    <span>banks of <b>${me.name}</b></span>
    <span>columns</span>
    <div class="mseg">${COLUMN_COUNTS.map((n) => html`<button class=${n === cols ? "on" : null} onclick=${() => setColumns(me, n)}>${n}</button>`)}</div>
    <span>${note}</span>
    ${picked ? html`<div class="rowsof"><b>${nameOf(picked.id)}</b>${rowButtons(me, picked)}</div>` : null}
  </div>`;
}

/** Where a scene has buttons, if not just on PGM / PVW: "PGM K1", "K2", "off". */
function rowsBadge(me: Me, scene: Scene): string {
  const shown = arrangement();
  const on = ["pvw", ...rowsOf(me).filter(isDskRow)].filter((row) => visible(shown, me, row, scene));
  if (on.length === 1 && on[0] === "pvw") return "";
  if (!on.length) return "off";
  return on.map((row) => (row === "pvw" ? "PGM" : "K" + row.slice(3))).join(" ");
}

/** A scene's tile: in a bank at `at`, or (null) among the scenes below. */
function tile(me: Me, scene: Scene, at: Place | null, extra: string | false = false): HTMLElement {
  const badge = rowsBadge(me, scene);
  const picture = scene.thumbnail ? `background-image: url("${scene.thumbnail}");` : null;
  return html`<div class=${classes("tile", scene.id === selected() && "sel", extra)} style=${picture} data-id=${scene.id} title=${nameOf(scene.id)}
      data-l=${at?.bank ?? null} data-k=${at?.column ?? null} onpointerdown=${(ev: PointerEvent) => dragTile(ev, me, scene, at)}>
    <span>${nameOf(scene.id)}</span>
    ${badge ? html`<i class=${badge === "off" ? "off" : null}>${badge}</i>` : null}
  </div>`;
}

/** A free place in a bank: tapped, the selected scene goes there. */
function freePlace(me: Me, at: Place, extra: string | false): HTMLElement {
  const put = () => {
    const id = selected();
    if (id) putScene(me, id, null, at);
  };
  return html`<div class=${classes("tile free", extra)} data-l=${at.bank} data-k=${at.column} onclick=${put}></div>`;
}

/** A bank's row: show it, its name, its places. */
function bankRow(me: Me, bank: (number | null)[], n: number): HTMLElement {
  const scenes = currentState().scenes;
  const cols = columnsOf(me);
  const name = nameField("bname", arrangement().banks[me.name]?.names?.[n] ?? "", groupsOf(bank) || "name", (v) => nameBank(me, n, v));
  const places = bank.map((i, column) => {
    const at = { bank: n, column };
    const apcEnd = column === 7 && cols > 8 && "apcend";
    return i !== null ? tile(me, scenes[i], at, apcEnd) : freePlace(me, at, apcEnd);
  });
  return html`<div class="lrow" style=${{ gridTemplateColumns: `34px minmax(90px, 1.4fr) repeat(${cols}, minmax(0, 1fr))` }}>
    <button class=${n === bankOf(me) ? "on" : null} title="show this bank" onclick=${() => showBank(n)}>${n + 1}</button>
    ${name}
    ${places}
  </div>`;
}

/** The scenes below, group by group (those in a bank dimmed), and RESET. */
function gallery(me: Me, inBanks: Set<number | null>): HTMLElement {
  const { scenes, groups } = currentState();
  const stock = (groups ?? []).flatMap((group, g) => {
    const inGroup = columns(g);
    if (!inGroup.length) return [];
    return [html`<h5>${group.name}</h5>`, ...inGroup.map((i) => tile(me, scenes[i], null, inBanks.has(i) && "placed"))];
  });
  const reset = ui.resetAsked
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
