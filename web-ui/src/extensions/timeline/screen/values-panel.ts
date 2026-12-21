import { keep, kept } from "../../../hosts/device-storage/device-storage.ts";
import { html } from "../../../hosts/dom/dom.ts";
import { divider } from "../../../hosts/divider/divider.ts";

/** What this device keeps the height under. */
const KEPT = "cn-timeline-values";
/** At first (px). */
const USUAL = 280;
/** Lower than this it closes (px): not even a fader's head would fit. */
const LOWEST = 90;

/** The place of the selected clip's or song's values, over the tracks. It keeps its height whatever is selected, so that the tracks stay
 *  under the finger; the bar under it is dragged, up to the top to close it. */
export class ValuesPanel {
  readonly element: HTMLElement;
  readonly divider: HTMLElement;
  #height = heightFrom(kept(KEPT));

  constructor(...strips: HTMLElement[]) {
    this.element = html`<div class="timelines__values">${strips}</div>`;
    this.divider = divider({
      begin: () => {
        const from = this.element.offsetHeight;
        return (down) => this.#set(from + down);
      },
      reset: () => this.#set(USUAL),
    });
    this.#show();
  }

  #set(height: number): void {
    this.#height = height < LOWEST ? 0 : height;
    this.#show();
    // (as high as there is room for, not as far as the pointer went)
    keep(KEPT, String(this.#height && this.element.offsetHeight));
  }

  #show(): void {
    this.element.style.height = `${this.#height}px`;
  }
}

function heightFrom(text: string | null): number {
  const height = Number(text ?? USUAL);
  return Number.isFinite(height) && height >= 0 ? height : USUAL;
}
