// The bar between the grid and the strip: dragged up or down, the grid's scene rows get lower or higher and the strip
// takes the rest. Kept on this device.
import { byId } from "../common.ts";
import { keep, ui } from "./ui.ts";

/** the rows' height, times their own */
const LOWEST = 0.45;
const HIGHEST = 2.5;

function setRows(scale: number): void {
  ui.rows = Math.min(HIGHEST, Math.max(LOWEST, scale));
  document.documentElement.style.setProperty("--rows", ui.rows.toFixed(3));
  keep("cn-rows", ui.rows.toFixed(3));
}

/** The scene rows' height at their own size (px): what a drag stretches. */
function stretchable(): number {
  // (the labels have the grid's rows; a bank out of sight has none)
  const heights = getComputedStyle(byId("labels")).gridTemplateRows.split(" ").map((h) => parseFloat(h) || 0);
  // the bank row, its line, SEL and the gap between the DSKs and PGM keep their height
  const fixed = 34 + 5 + 42 + heights.filter((h) => h === 4).length * 4;
  return Math.max(1, (heights.reduce((a, b) => a + b, 0) - fixed) / ui.rows);
}

setRows(ui.rows);

const bar = byId("divider");
let from: { y: number; rows: number; per: number } | null = null;
bar.addEventListener("pointerdown", (ev) => {
  bar.setPointerCapture(ev.pointerId);
  from = { y: ev.clientY, rows: ui.rows, per: stretchable() };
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
