// Banks: eight sets of columns per ME, as the show has them (laterna_core::show::banks), one of them shown.
import { html, classes } from "../common.ts";
import type { Me, Scene } from "../generated/index.ts";
import { currentState, message, redraw } from "./link.ts";
import { layout, saveLayout, isKeyRow, rowsOf, rowLabel, visible, columns, type Row } from "./layout.ts";

export const BANKS = 8;

/** a bank: per column, the scene's entry index or null */
export type Bank = (number | null)[];

/** How many columns a bank of the ME has. */
export function columnsOf(me: Me): number {
  return layout().banks[me.name]?.cols ?? 8;
}

/** The ME's banks: its own, else its visible scenes group by group, one bank after the other. */
export function banksOf(me: Me): Bank[] {
  const l = layout();
  const entries = currentState().entries;
  const cols = columnsOf(me);
  const own = l.banks[me.name]?.slots;
  let filled: Bank[];
  if (own) {
    const indexOf = new Map(entries.map((e, i) => [e.id, i]));
    filled = own.map((bank) => bank.map((id) => (id === null ? null : (indexOf.get(id) ?? null))));
  } else {
    const rows = rowsOf(me);
    const groups = currentState().groups ?? [];
    const shown = groups.flatMap((_, g) => columns(g)).filter((i) => rows.some((row) => visible(l, me, row, entries[i])));
    filled = Array.from({ length: BANKS }, (_, k) => shown.slice(k * cols, (k + 1) * cols));
  }
  return Array.from({ length: BANKS }, (_, k) => Array.from({ length: cols }, (_, c) => filled[k]?.[c] ?? null));
}

/** The ME's banks with scene ids. */
export function slotIds(me: Me): (string | null)[][] {
  const entries = currentState().entries;
  return banksOf(me).map((bank) => bank.map((i) => (i === null ? null : entries[i].id)));
}

/** a bank chosen here, until the show has it */
let bankChosen: { me: string; n: number; at: number } | null = null;

/** The bank the ME shows: the one chosen here (for a moment), else the show's. */
export function bankOf(me: Me): number {
  const settled = bankChosen && (bankChosen.me !== me.name || me.bank === bankChosen.n || Date.now() - bankChosen.at > 600);
  if (settled) bankChosen = null;
  return bankChosen?.n ?? me.bank ?? 0;
}

/** Shows bank `n` of the active ME. */
export function showBank(n: number): void {
  const me = currentState().mes[currentState().active];
  if (n < 0 || n >= BANKS) return;
  bankChosen = { me: me.name, n, at: Date.now() };
  message({ bank: { me: me.name, n } });
  redraw();
}

/** The groups a bank's scenes are from, as its name. */
export function groupsOf(bank: Bank): string {
  const { entries, groups } = currentState();
  const names = bank.filter((i) => i !== null).map((i) => groups?.[entries[i].group]?.name);
  return [...new Set(names)].join(", ");
}

/** A bank's name: its own (arrange), else the groups its scenes are from. */
export function bankName(me: Me, n: number, bank: Bank): string {
  return layout().banks[me.name]?.names?.[n] || groupsOf(bank);
}

/** Buttons for the rows of the ME a scene has a button on (PGM / PVW, each key), to switch them. */
export function rowButtons(me: Me, e: Scene): HTMLElement[] {
  const rows = ["pvw", ...rowsOf(me).filter(isKeyRow)];
  return rows.map((row) => {
    const on = visible(layout(), me, row, e);
    const label = row === "pvw" ? "PGM / PVW" : rowLabel(row);
    return html`<button class=${classes("rowb", on && "on")} onclick=${() => setVisible(me, row, e, !on)}>${label}</button>`;
  });
}

/** Scene `e` gets a button on `row` of the ME, or loses it. */
function setVisible(me: Me, row: Row, e: Scene, on: boolean): void {
  const l = layout();
  const own = l.banks[me.name];
  // every scene stays in its place, also one that has no button any more
  const banks = own?.slots ? l.banks : { ...l.banks, [me.name]: { ...own, cols: columnsOf(me), slots: slotIds(me) } };
  const meVisibility = { ...(l.vis[me.name] ?? {}) };
  for (const r of isKeyRow(row) ? [row] : ["pvw", "pgm"]) meVisibility[r] = { ...(meVisibility[r] ?? {}), [e.id]: on };
  saveLayout({ ...l, banks, vis: { ...l.vis, [me.name]: meVisibility } });
}
