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

function sendBrightness(): void {
  sentAt = Date.now();
  act("brightness", { value: draggedTo });
}

function dragBrightness(v: number): void {
  draggedTo = v;
  renderBrightness(v);
  clearTimeout(sendTimer);
  const wait = SEND_EVERY_MS - (Date.now() - sentAt);
  if (wait <= 0) sendBrightness();
  else sendTimer = setTimeout(sendBrightness, wait);
}

const brightness = fader(0, 1, 1, dragBrightness, (held) => (dragging = held));
byId("master").append(brightness, html`<span class="fn"></span>`);

/** The ME's brightness: the show's, or where it is being dragged to. */
export function renderBrightness(v: number): void {
  const shown = dragging ? draggedTo : v;
  if (!dragging) brightness.show(v);
  byId("brightval").textContent = `${Math.round(shown * 100)}%`;
  byId("master").classList.toggle("low", shown < 0.995);
}

/** Which ME and bank the APC plays (behind ⋯). */
export function renderController(c: Controller): void {
  byId("apc").hidden = !c?.device;
  if (c?.device) byId("apcinfo").textContent = `· ${c.me} · bank ${c.bank}`;
}

/** Marks fader `n` of the APC on a fader of the page: where the hardware fader is (until it has picked up the value),
 *  its number. */
function markFader(box: Element, f: ControllerFader | null, n: number): void {
  const hardware = box.querySelector<HTMLElement>(".hw")!;
  const number = box.querySelector<HTMLElement>(".fn")!;
  hardware.hidden = f?.hw == null || f.caught;
  hardware.style.setProperty("--hw", String(f?.hw ?? 0));
  number.textContent = f ? `fader ${n}` : "";
  number.classList.toggle("caught", !!f?.caught);
}

/** The APC's faders 1 to 8 on the strip: the SEL scene's first sliders and colours, in order; the last one is the
 *  brightness. */
export function renderFaders(c: Controller): void {
  const playsThisScene = c?.device && c.sel === selected;
  byId("strip")
    .querySelectorAll(".vert")
    .forEach((box, k) => markFader(box, playsThisScene && k < 8 ? c.faders[k] : null, k + 1));
  markFader(byId("master"), c?.device ? c.faders[8] : null, 9);
}
