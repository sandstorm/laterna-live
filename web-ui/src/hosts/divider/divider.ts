import { html } from "../dom/dom.ts";
import "./divider.css";

interface DividerDrag {
  /** Pressed: what follows the pointer from here, with how far down it is since then (px). */
  begin(): (down: number) => void;
  /** Double click: as it was at first. */
  reset(): void;
}

/** The bar between two parts of a screen, dragged up or down to give one of them more room. */
export function divider({ begin, reset }: DividerDrag): HTMLElement {
  const bar = html`<div class="divider" title="Drag: height" ondblclick=${reset}><span class="divider__grip"></span></div>`;
  let held: { y: number; follow(down: number): void } | null = null;
  bar.onpointerdown = (event) => {
    bar.setPointerCapture(event.pointerId);
    held = { y: event.clientY, follow: begin() };
    bar.classList.add("divider--held");
  };
  bar.onpointermove = (event) => held?.follow(event.clientY - held.y);
  bar.onpointerup = bar.onpointercancel = () => {
    held = null;
    bar.classList.remove("divider--held");
  };
  return bar;
}
