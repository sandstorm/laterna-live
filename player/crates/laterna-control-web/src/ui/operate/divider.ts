// The bar between the grid and the strip: dragged up or down, the grid's scene rows get lower or higher and the strip
// takes the rest. Kept on this device. On a low screen the rows are lower than that: a whole row of faders always fits.
import { byId } from "../common.ts";
import { keep, ui } from "./ui.ts";

/** the rows' height, times their own */
const LOWEST = 0.45;
const HIGHEST = 2.5;

/** the rows as they are now: as wanted (`ui.rows`), or lower */
let shown = 0;

function clamp(scale: number): number {
  return Math.min(HIGHEST, Math.max(LOWEST, scale));
}

function show(rows: number): void {
  if (Math.abs(rows - shown) < 0.002) return;
  shown = rows;
  document.documentElement.style.setProperty("--rows", shown.toFixed(3));
}

/** wanted by hand: as far as the faders leave room */
function setRows(scale: number): void {
  ui.rows = Math.min(clamp(scale), highest());
  show(ui.rows);
  keep("cn-rows", ui.rows.toFixed(3));
}

/** The scene rows' height at their own size (px): what a drag stretches. */
function stretchable(): number {
  // (the labels have the grid's rows; a bank out of sight has none)
  const heights = getComputedStyle(byId("labels")).gridTemplateRows.split(" ").map((h) => parseFloat(h) || 0);
  // the bank row, its line, SEL and the gap between the DSKs and PGM keep their height
  const fixed = 34 + 5 + 42 + heights.filter((h) => h === 4).length * 4;
  return Math.max(1, (heights.reduce((a, b) => a + b, 0) - fixed) / shown);
}

/** the lowest a fader gets (px, as in strip.css) */
const LOWEST_FADER = 64;

/** What the desk needs for the strip's head and one row of faders (px). */
function deskNeeds(): number {
  const strip = byId("strip");
  const box = strip.hidden ? byId("brightness") : strip.querySelector<HTMLElement>(".vert");
  const fader = box?.querySelector<HTMLElement>(".vf");
  if (!box || !fader) return 0;
  const head = strip.hidden ? 0 : strip.querySelector<HTMLElement>(".shead")!.offsetHeight;
  // (24: the line over the strip, the gap under its head, its padding)
  return head + box.offsetHeight - fader.offsetHeight + LOWEST_FADER + 24;
}

/** The highest the rows may be for that. A page so low that it scrolls as a whole (strip.css) has room for all. */
function highest(): number {
  const desk = byId("desk");
  if (desk.hidden || matchMedia("(max-height: 560px)").matches) return HIGHEST;
  return clamp(shown + (desk.clientHeight - deskNeeds()) / stretchable());
}

/** The rows as wanted, or lower if the faders need the room: after the window, the grid or the strip changed. */
export function fitRows(): void {
  if (!byId("desk").hidden) show(Math.min(ui.rows, highest()));
}

show(clamp(ui.rows));
new ResizeObserver(fitRows).observe(byId("desk"));

const bar = byId("divider");
let from: { y: number; rows: number; per: number } | null = null;
bar.addEventListener("pointerdown", (ev) => {
  bar.setPointerCapture(ev.pointerId);
  from = { y: ev.clientY, rows: shown, per: stretchable() };
  bar.classList.add("on");
});
bar.addEventListener("pointermove", (ev) => {
  if (from) setRows(from.rows + (ev.clientY - from.y) / from.per);
});
const end = () => {
  from = null;
  bar.classList.remove("on");
};
bar.addEventListener("pointerup", end);
bar.addEventListener("pointercancel", end);
bar.addEventListener("dblclick", () => setRows(1));
