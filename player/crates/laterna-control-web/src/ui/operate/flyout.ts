// Flyouts: what is not needed all the time, over the page next to its button; one at a time.

/** the button the open flyout belongs to */
export let flyoutButton: HTMLElement | null = null;

/** Opens `panel` next to `anchor`; the same button again closes it (then false). */
export function openFlyout(panel: HTMLElement, anchor: HTMLElement): boolean {
  const again = !panel.hidden && flyoutButton === anchor;
  closeFlyout();
  if (again) return false;
  flyoutButton = anchor;
  panel.hidden = false;
  const at = anchor.getBoundingClientRect();
  const width = panel.offsetWidth;
  panel.style.left = Math.max(8, Math.min(innerWidth - width - 8, at.right - width)) + "px";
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
  flyoutButton = null;
}

// a tap beside it closes it (and does what it does)
document.addEventListener(
  "pointerdown",
  (ev) => {
    const target = ev.target as Element;
    if (flyoutButton && !target.closest(".fly") && !flyoutButton.contains(target)) closeFlyout();
  },
  true,
);
