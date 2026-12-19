// The buttons for a new output: a DeckLink device, an HDMI display, Syphon, the DeckLink wizard.
import { html } from "../common.ts";
import type { Device, SetupRoute } from "../generated/index.ts";
import { parseDeckLink } from "./model.ts";
import { setup, info, selectOutput } from "./state.ts";
import { edit } from "./cards.ts";
import { openWizard } from "./wizard.ts";

/** A new output's routing: on, the program of `me`, fading with FTB. */
function newOutput(sink: Partial<SetupRoute>, me: string): void {
  edit(() => {
    setup.draft.push({ ...sink, me, feed: "program", ftb: true, open: true } as SetupRoute);
    selectOutput(setup.draft.length - 1);
  });
}

/** A Syphon name no other output has. */
function freeSyphonName(): string {
  let name = "Laterna";
  for (let k = 2; setup.draft.some((r) => r.syphon === name); k++) name = `Laterna ${k}`;
  return name;
}

/** The buttons for a new output: each DeckLink device not used yet, an HDMI output per free display (for an ME
 *  without one), Syphon, the DeckLink wizard. */
export function addButtons(): HTMLElement[] {
  const firstMe = info().mes[0]?.name;
  const usedDevices = new Set(setup.draft.filter((r) => r.decklink !== undefined).map((r) => parseDeckLink(r.decklink!).dev));
  const addDeckLink = (d: Device) => {
    const mode = d.modes.find((m) => m === "1080p50") ?? d.modes[0] ?? "1080p50";
    newOutput({ decklink: `${d.id}:${mode}:fill` }, firstMe);
  };
  const buttons = info()
    .devices.filter((d) => !usedDevices.has(d.id))
    .map((d) => html`<button onclick=${() => addDeckLink(d)}>+ DeckLink ${d.id}: ${d.name}</button>`);
  // one HDMI output per ME, on a display no other one uses
  const meWithoutWindow = info().mes.find((m) => !setup.draft.some((r) => r.window && r.me === m.name))?.name;
  if (info().windows && meWithoutWindow !== undefined) {
    (info().displays ?? []).forEach((name, k) => {
      if (setup.draft.some((r) => r.window && r.open && r.display === k)) return;
      buttons.push(html`<button onclick=${() => newOutput({ window: true, display: k }, meWithoutWindow)}>+ HDMI: ${name}</button>`);
    });
  }
  if (info().syphon) buttons.push(html`<button onclick=${() => newOutput({ syphon: freeSyphonName() }, firstMe)}>+ Syphon</button>`);
  if (info().setup) {
    buttons.push(html`<button title="step by step: which connector is which, format, fill + key" onclick=${openWizard}>DeckLink setup…</button>`);
  }
  if (!info().devices.length) buttons.push(html`<span class="note">no DeckLink devices found (driver installed? card connected?)</span>`);
  return buttons;
}
