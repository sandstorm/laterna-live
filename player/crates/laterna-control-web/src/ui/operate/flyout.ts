// Flyouts: what is not needed all the time, over the page next to its button; one at a time.

import { ui } from "./ui.ts";

/** Opens `panel` next to `anchor`; the same button again closes it (then false). */
export function openFlyout(panel: HTMLElement, anchor: HTMLElement): boolean {
  const again = !panel.hidden && ui.flyoutButton === anchor;
  closeFlyout();
  if (again) return false;
  ui.flyoutButton = anchor;
  anchor.classList.add("open");
  panel.hidden = false;
  const at = anchor.getBoundingClientRect();
  const width = panel.offsetWidth;
  // (from the edge of the button that is nearer to the edge of the page)
  const left = at.left < innerWidth / 2 ? at.left : at.right - width;
  panel.style.left = Math.max(8, Math.min(innerWidth - width - 8, left)) + "px";
  placeFlyout(panel, at);
  return true;
}

/** Puts the flyout under its button, above it, or wherever it fits. */
export function placeFlyout(panel: HTMLElement, at: DOMRect): void {
  const height = panel.offsetHeight;
  const below = at.bottom + 6;
  const above = at.top - 6 - height;
  let top: number;
  if (below + height <= innerHeight - 8) top = below;
  else if (above >= 8) top = above;
  else top = Math.max(8, innerHeight - 8 - height);
  panel.style.top = top + "px";
}

/** Closes the open flyout. */
export function closeFlyout(): void {
  for (const panel of document.querySelectorAll<HTMLElement>(".fly")) panel.hidden = true;
  ui.flyoutButton?.classList.remove("open");
  ui.flyoutButton = null;
}

// a tap beside it closes it (and does what it does)
document.addEventListener(
  "pointerdown",
  (ev) => {
    const target = ev.target as Element;
    if (ui.flyoutButton && !target.closest(".fly") && !ui.flyoutButton.contains(target)) closeFlyout();
  },
  true,
);
