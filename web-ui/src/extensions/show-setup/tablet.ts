import type { ShowSetup } from "../../generated/index.ts";
import { html } from "../../hosts/dom/dom.ts";

/** How a tablet gets to this page: the QR code of its address, and the addresses to type. */
export function tablet({ qrCode, addresses }: ShowSetup): HTMLElement {
  if (!addresses.length) {
    return html`<p class="show-setup__hint">no network</p>`;
  }
  return html`<div class="show-setup__tablet">
    ${qrCode ? html`<img class="show-setup__code" alt=${`QR code of ${addresses[0]}`} src=${`data:image/svg+xml,${encodeURIComponent(qrCode)}`}>` : null}
    <div>
      ${addresses.map((address) => html`<p class="show-setup__path">${address}</p>`)}
    </div>
  </div>`;
}
