// Behind ⋯: the links, AUTO's rate, the DSKs, the APC, automix, the switches for the computer's windows, health and the log.
import { byId, html, morphChildren } from "../common.ts";
import type { Dsk, Me, UiState } from "../generated/index.ts";
import { state, act, currentState, message } from "./link.ts";
import { nameOf } from "./arrangement.ts";
import { renderHealth } from "./health.ts";
import { openFlyout } from "./flyout.ts";

/** automix's choices: beats between takes (0: off) */
const AUTOMIX_BEATS = [0, 8, 16, 32, 64];

/** A DSK: its source, armed / on air, the level, the rate (switching happens in the grid's DSK rows). */
function dskLayer(dsk: Dsk, index: number): HTMLElement {
  const status = dsk.level > 0 ? html`<span class="state air">ON AIR</span>` : dsk.tie ? html`<span class="state armed">ARMED</span>` : null;
  return html`<div class="keylayer">
    <div class="title">DSK ${index + 1} · <b>${dsk.source ? nameOf(dsk.source) : "no source"}</b>${status}</div>
    <div class="bar"><div style=${{ width: `${dsk.level * 100}%` }}></div></div>
    <div class="rate">
      <button onclick=${() => act("dskrate-", { dsk: index })}>−</button>
      <div class="val">${dsk.rate.toFixed(2)} s</div>
      <button onclick=${() => act("dskrate+", { dsk: index })}>+</button>
    </div>
  </div>`;
}

/** The active ME's DSKs. */
export function renderKeys(me: Me): void {
  morphChildren(byId("keylayers"), (me.dsks ?? []).map(dskLayer));
}

/** AUTO's rate, automix, the switches, the log (kept at its end when it was there). */
export function renderMore(state: UiState, me: Me): void {
  byId("rate").textContent = byId("autorate").textContent = `${me.transitionRate.toFixed(2)} s`;
  for (const button of byId("automix").querySelectorAll<HTMLElement>("button")) button.classList.toggle("on", Number(button.dataset.beats) === me.automix);
  byId("editorreload").classList.toggle("on", state.editorReload === "program");
  byId("editorreload").hidden = !state.editor && !state.scenes.some((scene) => scene.kind !== "cables");
  byId("alwaysontop").classList.toggle("on", state.alwaysOnTop);
  byId("alwaysontop").hidden = state.windowMode === "headless";
  const log = byId("log");
  const atEnd = log.scrollTop + log.clientHeight >= log.scrollHeight - 4;
  const text = state.log.join("\n");
  if (log.textContent === text) return;
  log.textContent = text;
  if (atEnd) log.scrollTop = log.scrollHeight;
}

byId("ratedn").onclick = () => act("rate-");
byId("rateup").onclick = () => act("rate+");
/** Reload on air after a save: on or off, the other way than the state says now. */
byId("editorreload").onclick = () => message({ editorReload: currentState().editorReload === "program" ? "preview" : "program" });
/** Multiview on top: on or off, the other way than the state says now. */
byId("alwaysontop").onclick = () => message({ alwaysOnTop: !currentState().alwaysOnTop });
byId("automix").append(
  ...AUTOMIX_BEATS.map((n) => html`<button data-beats=${n} onclick=${() => act("automix", { value: n })}>${n ? `${n} beats` : "off"}</button>`),
);
byId("output").onclick = () => act("output");
byId("fullscreen").onclick = () => act("fullscreen");
byId("rescan").onclick = () => act("rescan");
/** Opens what is behind ⋯, with the health as it is now. */
function openMore(): void {
  if (state) renderHealth(state);
  openFlyout(byId("flymore"), byId("more"));
}
byId("more").onclick = openMore;
