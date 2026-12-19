// Flyouts: what is not needed all the time, over the page next to its button; one at a time.

/** the button the open flyout belongs to */
export let flyFor = null;

/** opens a flyout next to `anchor` (the same button again closes it) */
export function fly(panel, anchor) {
  const again = !panel.hidden && flyFor === anchor;
  closeFly();
  if (again) return false;
  flyFor = anchor;
  panel.hidden = false;
  const r = anchor.getBoundingClientRect(), w = panel.offsetWidth;
  panel.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.right - w)) + "px";
  placeFly(panel, r);
  return true;
}
/** under its button, above it, or wherever it fits */
export function placeFly(panel, r) {
  const h = panel.offsetHeight, below = r.bottom + 6;
  panel.style.top = (below + h <= innerHeight - 8 ? below : r.top - 6 - h >= 8 ? r.top - 6 - h : Math.max(8, innerHeight - 8 - h)) + "px";
}
export function closeFly() {
  for (const p of document.querySelectorAll(".fly")) p.hidden = true;
  flyFor = null;
}

// a tap beside it closes it (and does what it does)
document.addEventListener("pointerdown", (ev) => {
  if (flyFor && !ev.target.closest(".fly") && !flyFor.contains(ev.target)) closeFly();
}, true);
