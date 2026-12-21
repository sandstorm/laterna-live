// Behind ⋯: the links, AUTO's rate, the DSKs, the APC, automix, the switches for the computer's windows, health and the log.
import { byId, html, morphChildren } from "../common.ts";
import type { Automix, Command, Dsk, Gap, Me, Take, UiState } from "../generated/index.ts";
import { state, currentState, onActiveMe, onDsk, send } from "./link.ts";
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
  send(onActiveMe({ do: "automix", automix }));
}

/** The active ME's automix as it is now. */
function automixNow(): Automix | null {
  const state = currentState();
  return state.mes[state.activeMe]?.automix ?? null;
}

/** The active ME's output window opened, or hidden when it is open. */
export function toggleOutputWindow(): Command {
  const state = currentState();
  return { do: "showWindow", me: state.activeMe, open: !state.mes[state.activeMe]?.windowOpen, display: null };
}

/** The active ME's output window fullscreen on its display. */
export function fullscreen(): Command {
  return { do: "fullscreen", me: currentState().activeMe };
}

/** how each ME's automix ran last: on again, it goes on that way */
const lastAutomix = new Map<number, Automix>();

/** AUTOMIX and key D: automix on the active ME as it ran last (else every 16 beats, AUTO), or off. */
export function toggleAutomix(): void {
  const last = lastAutomix.get(currentState().activeMe);
  setAutomix(automixNow() ? null : (last ?? { gap: { every: 16 }, take: "auto" }));
}

/** AUTOMIX over CUT: lit while it is on, with its beats. */
function renderAutomixButton(automix: Automix | null): void {
  const gap = JSON.stringify(automix?.gap ?? null);
  const label = GAPS.find(([, choice]) => JSON.stringify(choice) === gap)?.[0] ?? "";
  byId("automixon").classList.toggle("on", !!automix);
  byId("automixgap").textContent = automix ? `${label.replace(" random", "")} beats` : "off";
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

/** KEEP COLOURS over CUT: lit while the ME keeps them; not to be had when what is on air has no main colour. */
function renderKeepColors(state: UiState, me: Me): void {
  const button = byId<HTMLButtonElement>("keepcolors");
  const onAir = state.scenes.find((scene) => scene.id === me.program?.scene);
  button.classList.toggle("on", me.keepsColors);
  button.disabled = !me.keepsColors && !onAir?.params.some((param) => param.kind === "color" && param.label === "colA");
}

/** The active ME's DSKs. */
export function renderKeys(me: Me): void {
  morphChildren(byId("keylayers"), (me.dsks ?? []).map(dskLayer));
}

/** AUTO's rate, automix, the switches, the log (kept at its end when it was there). */
export function renderMore(state: UiState, me: Me): void {
  byId("rate").textContent = byId("autorate").textContent = `${me.transitionRate.toFixed(2)} s`;
  if (me.automix) lastAutomix.set(state.activeMe, me.automix);
  renderAutomixButton(me.automix ?? null);
  renderKeepColors(state, me);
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

byId("automixon").onclick = toggleAutomix;
/** The colours kept, or each scene in its own, the other way than the state says now. */
byId("keepcolors").onclick = () => send(onActiveMe({ do: "keepColors", on: !currentState().mes[currentState().activeMe].keepsColors }));
byId("ratedn").onclick = () => send(onActiveMe({ do: "rateDown" }));
byId("rateup").onclick = () => send(onActiveMe({ do: "rateUp" }));
/** Reload on air after a save: on or off, the other way than the state says now. */
byId("editorreload").onclick = () => send({ do: "setEditorReload", reload: currentState().editorReload === "program" ? "preview" : "program" });
/** Multiview on top: on or off, the other way than the state says now. */
byId("alwaysontop").onclick = () => send({ do: "setAlwaysOnTop", on: !currentState().alwaysOnTop });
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
byId("output").onclick = () => send(toggleOutputWindow());
byId("fullscreen").onclick = () => send(fullscreen());
byId("rescan").onclick = () => send({ do: "rescan" });
/** Opens what is behind ⋯, with the health as it is now. */
function openMore(): void {
  if (state) renderHealth(state);
  openFlyout(byId("flymore"), byId("more"));
}
byId("more").onclick = openMore;
