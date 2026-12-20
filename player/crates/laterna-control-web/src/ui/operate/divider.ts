// The bar between the grid and the strip: dragged up or down, the grid's scene rows get lower or higher and the strip
// takes the rest. Kept on this device.
import { byId } from "../common.ts";

/** the rows' height, times their own */
const LOWEST = 0.45;
const HIGHEST = 2.5;
const KEPT = "cn-rows";

function setRows(scale: number): void {
  const rows = Math.min(HIGHEST, Math.max(LOWEST, scale));
  document.documentElement.style.setProperty("--rows", rows.toFixed(3));
  localStorage.setItem(KEPT, rows.toFixed(3));
}

function rows(): number {
  return Number(getComputedStyle(document.documentElement).getPropertyValue("--rows")) || 1;
}

/** The scene rows' height at their own size (px): what a drag stretches. */
function stretchable(): number {
  const grid = document.querySelector<HTMLElement>("#grid .grid");
  if (!grid) return 1;
  const heights = getComputedStyle(grid).gridTemplateRows.split(" ").map(parseFloat);
  // the bank row, its rule, SEL and the gaps between the DSKs and PGM keep their height
  const fixed = 34 + 5 + 42 + heights.filter((h) => h === 4).length * 4;
  return Math.max(1, (heights.reduce((a, b) => a + b, 0) - fixed) / rows());
}

const saved = Number(localStorage.getItem(KEPT));
if (saved) setRows(saved);

const bar = byId("divider");
let from: { y: number; rows: number; per: number } | null = null;
bar.addEventListener("pointerdown", (ev) => {
  bar.setPointerCapture(ev.pointerId);
  from = { y: ev.clientY, rows: rows(), per: stretchable() };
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
