import type { Clip } from "../../../generated/index.ts";
import { classes, html, svg } from "../../../hosts/dom/dom.ts";
import { dissolveOf, seenFrom } from "../model/tracks/dissolves.ts";
import "./dissolve.css";

/** How a dissolve is drawn. */
export interface DissolveLook {
  readonly isSelected: boolean;
  readonly isLocked: boolean;
  /** Seconds as a width. */
  px(seconds: number): string;
}

/** The dissolve into `clip`, over the edit: a box with two diagonals, as wide as both clips are mixed; its ends are dragged
 *  (`data-part`) to make it longer or shorter, on both sides of the edit at once. */
export function dissolveBox(clip: Clip, { isSelected, isLocked, px }: DissolveLook): HTMLElement {
  const look = classes("dissolve", isSelected && "dissolve--selected", isLocked && "dissolve--locked");
  return html`<div class=${look} data-dissolve=${clip.id} title="Dissolve" style=${{ left: px(seenFrom(clip)), width: px(dissolveOf(clip)) }}>
    ${svg`<svg class="dissolve__bow" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><path d="M0 0L100 100M0 100L100 0" vector-effect="non-scaling-stroke"></path></svg>`}
    <i class="dissolve__edge dissolve__edge--start" data-part="start"></i><i class="dissolve__edge dissolve__edge--end" data-part="end"></i>
  </div>`;
}
