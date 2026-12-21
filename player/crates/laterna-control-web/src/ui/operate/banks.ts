// Banks: eight sets of columns per ME, as the show has them (laterna_core::show::banks), one of them shown.
import { html, classes } from "../common.ts";
import type { Me, Scene } from "../generated/index.ts";
import { currentState, redraw, send } from "./link.ts";
import { arrangement, saveArrangement, isDskRow, rowsOf, rowLabel, visible, columns, type Row } from "./arrangement.ts";

export const BANKS = 8;

/** a bank: per column, the scene's entry index or null */
export type Bank = (number | null)[];

/** How many columns a bank of the ME has. */
export function columnsOf(me: Me): number {
  return arrangement().banks[me.name]?.cols ?? 8;
}

/** The ME's banks: its own, else its visible scenes group by group, one bank after the other. */
export function banksOf(me: Me): Bank[] {
  const shown = arrangement();
  const scenes = currentState().scenes;
  const cols = columnsOf(me);
  const own = shown.banks[me.name]?.slots;
  let filled: Bank[];
  if (own) {
    const indexOf = new Map(scenes.map((scene, i) => [scene.id, i]));
    filled = own.map((bank) => bank.map((id) => (id === null ? null : (indexOf.get(id) ?? null))));
  } else {
    const rows = rowsOf(me);
    const groups = currentState().groups ?? [];
    const placed = groups.flatMap((_, g) => columns(g)).filter((i) => rows.some((row) => visible(shown, me, row, scenes[i])));
    filled = Array.from({ length: BANKS }, (_, k) => placed.slice(k * cols, (k + 1) * cols));
  }
  return Array.from({ length: BANKS }, (_, k) => Array.from({ length: cols }, (_, c) => filled[k]?.[c] ?? null));
}

/** The ME's banks with scene ids. */
export function slotIds(me: Me): (string | null)[][] {
  const scenes = currentState().scenes;
  return banksOf(me).map((bank) => bank.map((i) => (i === null ? null : scenes[i].id)));
}

/** how long (ms) a bank chosen here holds without the show having it: a slow show does not throw the page back */
const CHOSEN_MS = 3000;
/** a bank chosen here, until the show has it */
let bankChosen: { me: string; n: number; at: number } | null = null;

/** The bank the ME shows: the one chosen here (for a moment), else the show's. */
export function bankOf(me: Me): number {
  const settled = bankChosen && (bankChosen.me !== me.name || me.bank === bankChosen.n || Date.now() - bankChosen.at > CHOSEN_MS);
  if (settled) bankChosen = null;
  return bankChosen?.n ?? me.bank ?? 0;
}

/** Shows bank `n` of the active ME. */
export function showBank(n: number): void {
  const state = currentState();
  const me = state.mes[state.activeMe];
  if (n < 0 || n >= BANKS) return;
  bankChosen = { me: me.name, n, at: Date.now() };
  send({ do: "bank", me: state.activeMe, bank: n });
  redraw();
}

/** The groups a bank's scenes are from, as its name. */
export function groupsOf(bank: Bank): string {
  const { scenes, groups } = currentState();
  const names = bank.filter((i) => i !== null).map((i) => groups?.[scenes[i].group]?.name);
  return [...new Set(names)].join(", ");
}

/** A bank's name: its own (arrange), else the groups its scenes are from. */
export function bankName(me: Me, n: number, bank: Bank): string {
  return arrangement().banks[me.name]?.names?.[n] || groupsOf(bank);
}

/** Buttons for the rows of the ME a scene has a button on (PGM / PVW, each DSK), to switch them. */
export function rowButtons(me: Me, scene: Scene): HTMLElement[] {
  const rows = ["pvw", ...rowsOf(me).filter(isDskRow)];
  return rows.map((row) => {
    const on = visible(arrangement(), me, row, scene);
    const label = row === "pvw" ? "PGM / PVW" : rowLabel(row);
    return html`<button class=${classes("rowb", on && "on")} onclick=${() => setVisible(me, row, scene, !on)}>${label}</button>`;
  });
}

/** `scene` gets a button on `row` of the ME, or loses it. */
function setVisible(me: Me, row: Row, scene: Scene, on: boolean): void {
  const shown = arrangement();
  const own = shown.banks[me.name];
  // every scene stays in its place, also one that has no button any more
  const banks = own?.slots ? shown.banks : { ...shown.banks, [me.name]: { ...own, cols: columnsOf(me), slots: slotIds(me) } };
  const meButtons = { ...(shown.buttons[me.name] ?? {}) };
  for (const r of isDskRow(row) ? [row] : ["pvw", "pgm"]) meButtons[r] = { ...(meButtons[r] ?? {}), [scene.id]: on };
  saveArrangement({ ...shown, banks, buttons: { ...shown.buttons, [me.name]: meButtons } });
}
