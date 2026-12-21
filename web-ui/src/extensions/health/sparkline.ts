import { html, svg } from "../../hosts/dom/dom.ts";

/** A minute as marks in a box of 240 by 30, a second 4 wide; beside it its value now, and a note under that. */
export interface Sparkline {
  readonly title: string;
  readonly hint: string;
  readonly marks: readonly SVGElement[];
  readonly value: string;
  readonly note: string | readonly Node[];
}

export function sparkline({ title, hint, marks, value, note }: Sparkline): HTMLElement {
  return html`<div class="sparkline" title=${hint}>
    <span class="sparkline__title">${title}</span>
    <svg class="sparkline__marks" viewBox="0 0 240 30">${marks}</svg>
    <span class="sparkline__value">${value}<small class="sparkline__note">${note}</small></span>
  </div>`;
}

/** `mark` with a tooltip. */
export function withTip(mark: SVGElement, tip: string): SVGElement {
  mark.append(svg`<title>${tip}</title>`);
  return mark;
}

export function secondsAgo(seconds: number): string {
  return seconds ? `${seconds} s ago` : "now";
}
