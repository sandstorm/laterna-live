/** Puts `element` before the first of `parent`'s children with a higher order; children without one (the sign, the tabs) stay
 *  first. */
export function insertInOrder(parent: HTMLElement, element: HTMLElement, order: number): void {
  element.dataset.order = String(order);
  const next = [...parent.children].find((child) => Number((child as HTMLElement).dataset.order ?? -Infinity) > order);
  parent.insertBefore(element, next ?? null);
}
