import type { ShowSetup } from "../../generated/index.ts";
import { html } from "../../hosts/dom/dom.ts";

/** How a tablet gets to this page: the QR code of its address, the addresses to type, and how it stays there. */
export function tablet({ qrCode, addresses }: ShowSetup): HTMLElement {
  if (!addresses.length) {
    return html`<p class="show-setup__hint">Only this computer reaches the page: it is in no network, or the switcher was started for this computer only (<code>--web 127.0.0.1:…</code>).</p>`;
  }
  const [first, ...others] = addresses;
  return html`<div class="show-setup__tablet">
    ${qrCode ? html`<img class="show-setup__code" alt=${`QR code of ${first}`} src=${`data:image/svg+xml,${encodeURIComponent(qrCode)}`}>` : null}
    <div>
      <p class="show-setup__hint">Point the tablet's camera at the code, in the same network as this computer. Or type:</p>
      <p class="show-setup__path">${first}</p>
      ${others.length ? html`<p class="show-setup__hint">If the tablet does not find that name: <span class="show-setup__path">${others.join(", ")}</span></p>` : null}
      <p class="show-setup__hint">Then Share › Add to Home Screen: it opens like an app, over the whole screen.</p>
      <p class="show-setup__hint">The PIN is in the address: whoever has it can run the show.</p>
    </div>
  </div>`;
}
