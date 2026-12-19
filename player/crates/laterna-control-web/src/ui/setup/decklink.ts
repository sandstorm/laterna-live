// A DeckLink output's part of its card: the mode and signal menus, the connectors, what may be wrong.
import { html } from "../common.ts";
import type { SetupRoute } from "../generated/index.ts";
import { SIGNALS, deckLinkSpec, modeFps, type DeckLinkSpec } from "./model.ts";
import { setup, info, ownFrameRate } from "./state.ts";
import { edit } from "./cards.ts";

/** The connectors of a DeckLink output and what each carries. */
export function connectors(spec: DeckLinkSpec): HTMLElement {
  switch (spec.signal) {
    case "fillkey":
      return html`<div class="conn"><span class="fill">SDI A: FILL</span><span class="key">SDI B: KEY</span></div>`;
    case "key":
      return html`<div class="conn"><span class="key">SDI: KEY (alpha)</span></div>`;
    case "internal":
      return html`<div class="conn"><span class="fill">SDI: KEYED OVER INPUT</span></div>`;
    default:
      return html`<div class="conn"><span class="fill">SDI: FILL</span></div>`;
  }
}

/** What may be wrong with a DeckLink output's settings: the key signal of a feed without alpha, a mode that is not
 *  the ME's frame rate or size. */
export function deckLinkNotes(r: SetupRoute, spec: DeckLinkSpec): HTMLElement[] {
  const notes: HTMLElement[] = [];
  const keySignal = spec.signal === "fillkey" || spec.signal === "key" || spec.signal === "internal";
  if (keySignal && (r.feed === "program" || r.feed === "clean")) {
    notes.push(html`<div class="note">a key signal carries the feed's alpha: with program / clean that is solid where the background is</div>`);
  }
  if (spec.signal === "fill" && (/^key\d+$/.test(r.feed) || r.feed === "keys")) {
    notes.push(html`<div class="note">a key feed as fill only: the keys show on black (use Fill + Key for a keyer)</div>`);
  }
  const rate = modeFps(spec.mode);
  const showRate = ownFrameRate(r.me) ?? setup.frameRate.draft;
  if (rate !== null && rate !== showRate) notes.push(html`<div class="note">runs at ${rate} fps, and ${r.me} with it; the show is at ${showRate}</div>`);
  const me = info().mes.find((m) => m.name === r.me);
  if (me && !spec.mode.startsWith(String(me.size[1]))) {
    notes.push(html`<div class="err">the mode may not fit: ${r.me} is ${me.size[0]}×${me.size[1]}</div>`);
  }
  return notes;
}

/** A DeckLink output's mode and signal menus. */
export function deckLinkMenus(i: number, spec: DeckLinkSpec): HTMLElement[] {
  const device = info().devices.find((d) => d.id === spec.dev);
  const modes = device?.modes?.length ? device.modes : [spec.mode];
  const setMode = (ev: Event) => edit(() => (setup.draft[i].decklink = deckLinkSpec({ ...spec, mode: (ev.target as HTMLSelectElement).value })));
  const setSignal = (ev: Event) => edit(() => (setup.draft[i].decklink = deckLinkSpec({ ...spec, signal: (ev.target as HTMLSelectElement).value })));
  return [
    html`<select onchange=${setMode}>${modes.map((m) => html`<option value=${m} selected=${m === spec.mode}>${m}</option>`)}</select>`,
    html`<select onchange=${setSignal}>
      ${Object.entries(SIGNALS).map(([signal, label]) => html`<option value=${signal} selected=${signal === spec.signal}>${label}</option>`)}
    </select>`,
  ];
}

