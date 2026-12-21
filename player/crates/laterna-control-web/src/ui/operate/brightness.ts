// The ME's brightness (the fader at the strip's right) and the APC: which ME and bank it plays, where its faders are.
import { byId, html } from "../common.ts";
import type { FaderView, SurfaceView } from "../generated/index.ts";
import { onActiveMe, send } from "./link.ts";
import { selected } from "./selection.ts";
import { fader } from "./widgets.ts";

/** at most this often the brightness goes out while it is dragged */
const SEND_EVERY_MS = 50;

// the ME's brightness: sent while dragging, the show's value shown otherwise
let dragging = false;
let draggedTo = 1;
let sentAt = 0;
let sendTimer: ReturnType<typeof setTimeout> | undefined;

/** Sends where the brightness was dragged to. */
function sendBrightness(): void {
  sentAt = Date.now();
  send(onActiveMe({ do: "brightness", brightness: draggedTo }));
}

/** The brightness fader is dragged: shown at once, sent at most every SEND_EVERY_MS. */
function dragBrightness(value: number): void {
  draggedTo = value;
  renderBrightness(value);
  clearTimeout(sendTimer);
  const wait = SEND_EVERY_MS - (Date.now() - sentAt);
  if (wait <= 0) sendBrightness();
  else sendTimer = setTimeout(sendBrightness, wait);
}

const brightness = fader(0, 1, 1, dragBrightness, (held) => (dragging = held));
byId("brightness").append(brightness, html`<span class="fn"></span>`);

/** The ME's brightness: the show's, or where it is being dragged to. */
export function renderBrightness(value: number): void {
  const shown = dragging ? draggedTo : value;
  if (!dragging) brightness.show(value);
  byId("brightval").textContent = `${Math.round(shown * 100)}%`;
  byId("brightness").classList.toggle("low", shown < 0.995);
}

/** Which ME and bank the APC plays (in the menu). */
export function renderSurface(surface: SurfaceView): void {
  byId("apc").hidden = !surface?.device;
  if (surface?.device) byId("apcinfo").textContent = `· ${surface.me} · bank ${surface.bank + 1}`;
}

/** Marks fader `n` of the APC on a fader of the page: where the hardware fader is (until it has picked up the value),
 *  its number. */
function markFader(box: Element, apcFader: FaderView | null, n: number): void {
  const hardware = box.querySelector<HTMLElement>(".hw")!;
  const number = box.querySelector<HTMLElement>(".fn")!;
  hardware.hidden = apcFader?.hardware == null || apcFader.pickedUp;
  hardware.style.setProperty("--hw", String(apcFader?.hardware ?? 0));
  number.textContent = apcFader ? `fader ${n}` : "";
  number.classList.toggle("picked-up", !!apcFader?.pickedUp);
}

/** The APC's faders 1 to 8 on the strip: the SEL scene's first sliders and colours, in order; the last one is the
 *  brightness. */
export function renderFaders(surface: SurfaceView): void {
  const playsThisScene = surface?.device && surface.selected === selected();
  byId("strip")
    .querySelectorAll(".vert")
    .forEach((box, k) => markFader(box, playsThisScene && k < 8 ? surface.faders[k] : null, k + 1));
  markFader(byId("brightness"), surface?.device ? surface.faders[8] : null, 9);
}
