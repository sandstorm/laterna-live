// The ME's brightness (the fader at the strip's right) and the APC: which ME and bank it plays, where its faders are.
import { byId, html } from "../common.ts";
import type { Controller, ControllerFader } from "../generated/index.ts";
import { act } from "./link.ts";
import { selected } from "./strip.ts";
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
  act("brightness", { value: draggedTo });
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

/** Which ME and bank the APC plays (behind ⋯). */
export function renderController(controller: Controller): void {
  byId("apc").hidden = !controller?.device;
  if (controller?.device) byId("apcinfo").textContent = `· ${controller.me} · bank ${controller.bank + 1}`;
}

/** Marks fader `n` of the APC on a fader of the page: where the hardware fader is (until it has picked up the value),
 *  its number. */
function markFader(box: Element, apcFader: ControllerFader | null, n: number): void {
  const hardware = box.querySelector<HTMLElement>(".hw")!;
  const number = box.querySelector<HTMLElement>(".fn")!;
  hardware.hidden = apcFader?.hw == null || apcFader.caught;
  hardware.style.setProperty("--hw", String(apcFader?.hw ?? 0));
  number.textContent = apcFader ? `fader ${n}` : "";
  number.classList.toggle("caught", !!apcFader?.caught);
}

/** The APC's faders 1 to 8 on the strip: the SEL scene's first sliders and colours, in order; the last one is the
 *  brightness. */
export function renderFaders(controller: Controller): void {
  const playsThisScene = controller?.device && controller.selected === selected;
  byId("strip")
    .querySelectorAll(".vert")
    .forEach((box, k) => markFader(box, playsThisScene && k < 8 ? controller.faders[k] : null, k + 1));
  markFader(byId("brightness"), controller?.device ? controller.faders[8] : null, 9);
}
