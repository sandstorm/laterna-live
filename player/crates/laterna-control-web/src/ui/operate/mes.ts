// The top line's MEs (what is on air and next, how it plays) and the red bar over everything: what is wrong now.
// Both are drawn whole from each state and morphed into the page (a button keeps being the one under the finger).
import { byId, html, classes, morphChildren, postJson } from "../common.ts";
import type { Me, OnPreview, OnProgram, Reply, UiState } from "../generated/index.ts";
import { send } from "./link.ts";
import { nameOf } from "./arrangement.ts";
import { recordLoad, renderHealth } from "./health.ts";
import { percent } from "./widgets.ts";

/** the failed outputs are being tried now (the button waits) */
let retrying = false;

/** Tries the failed outputs now, not after the wait. */
async function retryNow(): Promise<void> {
  retrying = true;
  try {
    const answer = await postJson<Reply>("/api/retry", null);
    if (!answer.ok) byId("hint").textContent = "not tried: " + answer.error;
  } catch {
    byId("hint").textContent = "switcher not reachable";
  }
  retrying = false;
}

/** What is wrong now in any ME, in lines; FTB and the DeckLink wizard first. */
function alarmLines(state: UiState): string[] {
  const lines = state.mes.flatMap((me) => {
    const problems = [...(me.error ? ["stopped: " + me.error] : []), ...(me.warnings ?? [])];
    return problems.map((problem) => `${me.name}: ${problem}`);
  });
  if (state.setupOffAir) lines.unshift("the DeckLink wizard is running (Setup): the DeckLink outputs are off air until it ends");
  const black = state.mes.find((me) => me.fadeToBlack.on || me.fadeToBlack.level > 0);
  if (black) lines.unshift(`${black.name} is faded to black (FTB)`);
  return lines;
}

/** The buttons of the red bar: fade up, fix the frame rate, try failed outputs now (with the countdown). */
function alarmButtons(state: UiState): HTMLElement[] {
  const buttons: HTMLElement[] = [];
  const black = state.mes.findIndex((me) => me.fadeToBlack.on || me.fadeToBlack.level > 0);
  if (black >= 0) buttons.push(html`<button onclick=${() => send({ me: black, do: "fadeToBlack", on: false })}>fade up</button>`);
  const wrongRate = state.mes.findIndex((me) => me.displayFit);
  if (wrongRate >= 0) {
    const me = state.mes[wrongRate];
    const fps = Number(me.frameRate.toFixed(2));
    const hz = Math.round(me.displayFit!.hz);
    buttons.push(
      html`<button title="the output display goes black for a moment" onclick=${() => send({ do: "displayRate", me: wrongRate })}>display → ${fps} Hz</button>`,
      html`<button title=${'until the switcher ends; for good: "frameRate" in show.json'} onclick=${() => send({ do: "showRate", me: wrongRate })}>show → ${hz} fps</button>`,
    );
  }
  const retryIn = state.mes.filter((me) => me.down?.length).map((me) => (me.retryIn === "now" ? 0 : me.retryIn.after));
  if (retryIn.length) {
    const soonest = Math.min(...retryIn);
    buttons.push(
      html`<span id="retryin">${soonest > 0 ? `trying again in ${soonest} s` : "trying again now…"}</span>`,
      html`<button title="an ME's DeckLink outputs restart together: black for about a second" disabled=${retrying} onclick=${retryNow}>try now</button>`,
    );
  }
  return buttons;
}

/** The red bar: what is wrong now in any ME; failed outputs come back by themselves, a button tries them at once. */
function renderAlarm(state: UiState): void {
  const lines = alarmLines(state);
  const box = byId("alarm");
  box.hidden = lines.length === 0;
  morphChildren(box, [html`<div class="what">${lines.map((line) => html`<div>${line}</div>`)}</div>`, ...alarmButtons(state)]);
}

/** "PGM <scene>" (or another tag): what is on a bus. */
function onBus(tagClass: string, tag: string, bus: OnProgram | OnPreview | null): HTMLElement {
  return html`<span class="on"><span class=${"tag " + tagClass}>${tag}</span>${" " + (bus ? nameOf(bus.scene) : "black")}</span>`;
}

/** An ME in the top line: its name, PGM and PVW (a tap makes it the active one); how it plays (a tap: the last
 *  minute, behind ⋯). */
function meSummary(me: Me, index: number, active: boolean): HTMLElement {
  const mixing = me.transitionPosition != null;
  const health = me.health;
  const dropped = health?.dropped ?? 0;
  const load = health?.headroom != null ? percent(1 - health.headroom) : "–";
  const dsksOnAir = (me.dsks ?? []).map((dsk, n) => (dsk.level > 0 ? html`<span class="tag pgm">DSK ${n + 1}</span>` : null));
  return html`<div class=${classes("me", active && "active")}>
    <button class="mename" onclick=${() => send({ do: "activeMe", me: index })}>
      <span class="name">${me.name}</span>
      ${onBus("pgm", mixing ? `${Math.round(me.transitionPosition! * 100)}%` : "PGM", me.program)}
      ${onBus(mixing ? "pgm" : "pvw", "PVW", me.preview)}
      ${dsksOnAir}
      ${me.automix ? html`<span class="tag warn">AUTOMIX</span>` : null}
      ${me.loading?.length ? html`<span class="tag warn">loading</span>` : null}
    </button>
    <button class=${classes("hb", health && !health.smooth ? "bad" : dropped ? "had" : null)}
      title="dropped frames in the last minute (red: it stutters now) · load. Tap: the last minute" onclick=${() => byId("more").click()}>
      <b>${dropped} dropped</b>${" · " + load}
    </button>
  </div>`;
}

/** Per ME: what is on air and next, how it plays; the ME buttons beside CUT / AUTO; the red bar. */
export function renderMes(state: UiState): void {
  renderAlarm(state);
  state.mes.forEach(recordLoad);
  morphChildren(byId("mebar"), state.mes.map((me, i) => meSummary(me, i, i === state.activeMe)));
  morphChildren(byId("mes"), state.mes.map((me, i) => html`<button class=${i === state.activeMe ? "on" : null} title=${me.name} onclick=${() => send({ do: "activeMe", me: i })}>${me.name}</button>`));
  if (!byId("flymore").hidden) renderHealth(state);
}
