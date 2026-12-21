// The menu (Laterna's sign): the links, AUTO's rate, the DSKs, the APC, the switches for the computer's windows, health and the log.
import { byId, html, morphChildren } from "../common.ts";
import type { Command, Dsk, Me, UiState } from "../generated/index.ts";
import { state, currentState, onActiveMe, onDsk, send } from "./link.ts";
import { nameOf } from "./arrangement.ts";
import { renderHealth } from "./health.ts";
import { openFlyout } from "./flyout.ts";

/** The active ME's output window opened, or hidden when it is open. */
export function toggleOutputWindow(): Command {
  const state = currentState();
  return { do: "showWindow", me: state.activeMe, open: !state.mes[state.activeMe]?.windowOpen, display: null };
}

/** The active ME's output window fullscreen on its display. */
export function fullscreen(): Command {
  return { do: "fullscreen", me: currentState().activeMe };
}

/** A DSK: its source, armed / on air, the level, the rate (switching happens in the grid's DSK rows). */
function dskLayer(dsk: Dsk, index: number): HTMLElement {
  const status = dsk.level > 0 ? html`<span class="state air">ON AIR</span>` : dsk.tie ? html`<span class="state armed">ARMED</span>` : null;
  return html`<div class="keylayer">
    <div class="title">DSK ${index + 1} · <b>${dsk.source ? nameOf(dsk.source) : "no source"}</b>${status}</div>
    <div class="bar"><div style=${{ width: `${dsk.level * 100}%` }}></div></div>
    <div class="rate">
      <button onclick=${() => send(onDsk(index, { do: "rateDown" }))}>−</button>
      <div class="val">${dsk.rate.toFixed(2)} s</div>
      <button onclick=${() => send(onDsk(index, { do: "rateUp" }))}>+</button>
    </div>
  </div>`;
}

/** KEEP COLOURS over CUT: marked while the ME keeps them, or waits for a scene that has some. */
function renderKeepColors(me: Me): void {
  byId("keepcolors").classList.toggle("on", me.keepsColors !== "off");
  byId("keepcolorswait").textContent = me.keepsColors === "waiting" ? "waits for colours" : "";
}

/** The active ME's DSKs. */
export function renderKeys(me: Me): void {
  morphChildren(byId("keylayers"), (me.dsks ?? []).map(dskLayer));
}

/** AUTO's rate, KEEP COLOURS, the switches, the log (kept at its end when it was there). */
export function renderMore(state: UiState, me: Me): void {
  byId("rate").textContent = byId("autorate").textContent = `${me.transitionRate.toFixed(2)} s`;
  renderKeepColors(me);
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

/** The colours kept, or each scene in its own, the other way than the state says now. */
byId("keepcolors").onclick = () => send(onActiveMe({ do: "keepColors", on: currentState().mes[currentState().activeMe].keepsColors === "off" }));
byId("ratedn").onclick = () => send(onActiveMe({ do: "rateDown" }));
byId("rateup").onclick = () => send(onActiveMe({ do: "rateUp" }));
/** Reload on air after a save: on or off, the other way than the state says now. */
byId("editorreload").onclick = () => send({ do: "setEditorReload", reload: currentState().editorReload === "program" ? "preview" : "program" });
/** Multiview on top: on or off, the other way than the state says now. */
byId("alwaysontop").onclick = () => send({ do: "setAlwaysOnTop", on: !currentState().alwaysOnTop });
byId("output").onclick = () => send(toggleOutputWindow());
byId("fullscreen").onclick = () => send(fullscreen());
byId("rescan").onclick = () => send({ do: "rescan" });
/** Opens the menu, with the health as it is now. */
function openMore(): void {
  if (state) renderHealth(state);
  openFlyout(byId("flymore"), byId("more"));
}
byId("more").onclick = openMore;
