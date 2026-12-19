// Behind ⋯: the links, AUTO's rate, the DSKs, the APC, automix, the switches for the computer's windows, health and the log.
import { byId, html, morphChildren } from "../common.ts";
import type { Automix, Dsk, Gap, Me, Take, UiState } from "../generated/index.ts";
import { state, act, currentState, message } from "./link.ts";
import { nameOf } from "./arrangement.ts";
import { renderHealth } from "./health.ts";
import { openFlyout } from "./flyout.ts";

/** automix's gaps between takes, in beats (null: off) */
const GAPS: [string, Gap | null][] = [
  ["off", null],
  ["4", { every: 4 }],
  ["8", { every: 8 }],
  ["16", { every: 16 }],
  ["32", { every: 32 }],
  ["4–16 random", { random: { min: 4, max: 16 } }],
];
/** how automix takes */
const TAKES: [Take, string][] = [
  ["cut", "CUT"],
  ["auto", "AUTO"],
  ["random", "CUT or AUTO"],
];

/** The active ME runs itself this way from now on (null: off). */
function setAutomix(automix: Automix | null): void {
  message({ automix: { me: null, automix } });
}

/** The active ME's automix as it is now. */
function automixNow(): Automix | null {
  const state = currentState();
  return state.mes[state.activeMe]?.automix ?? null;
}

/** Key D: automix on the active ME (every 16 beats, AUTO), or off. */
export function toggleAutomix(): void {
  setAutomix(automixNow() ? null : { gap: { every: 16 }, take: "auto" });
}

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
  const gap = JSON.stringify(me.automix?.gap ?? null);
  for (const button of byId("automix").querySelectorAll<HTMLElement>("button")) button.classList.toggle("on", button.dataset.gap === gap);
  for (const button of byId("automixtake").querySelectorAll<HTMLButtonElement>("button")) {
    button.classList.toggle("on", button.dataset.take === me.automix?.take);
    button.disabled = !me.automix;
  }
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
  ...GAPS.map(([label, gap]) => {
    /** this gap from now on (the take as it was), or off */
    const choose = () => setAutomix(gap && { gap, take: automixNow()?.take ?? "auto" });
    return html`<button data-gap=${JSON.stringify(gap)} onclick=${choose}>${label}</button>`;
  }),
);
byId("automixtake").append(
  ...TAKES.map(([take, label]) => {
    /** this take from now on (automix on) */
    const choose = () => {
      const now = automixNow();
      if (now) setAutomix({ ...now, take });
    };
    return html`<button data-take=${take} onclick=${choose}>${label}</button>`;
  }),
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
