// Operate: draws every state the show sends; the keys for a keyboard.
import { byId } from "../common.ts";
import type { Action, Me, UiState } from "../generated/index.ts";
import { state, act, start, message } from "./link.ts";
import { arrangement, arrangementText, settleArrangement } from "./arrangement.ts";
import { bankOf, showBank } from "./banks.ts";
import { arranging, toggleArrange, needsBuild, built } from "./view.ts";
import { renderMes } from "./mes.ts";
import { buildGrid, tally, sceneOrder } from "./grid.ts";
import { buildArrange } from "./arrange.ts";
import { drag } from "./arrange-drag.ts";
import { selected, select, syncSelected, renderStrip } from "./strip.ts";
import { renderBeat } from "./beat.ts";
import { renderBrightness, renderSurface, renderFaders } from "./brightness.ts";
import { renderKeys, renderMore } from "./more.ts";
import { flyoutButton, closeFlyout } from "./flyout.ts";
import "./awake.ts";

/** What the grid (or arrange) is built from: what is on air only colours its buttons, so a take never builds it. */
function gridBuiltFrom(state: UiState, me: Me): string {
  const scenes = state.scenes.map((scene) => scene.id + (scene.thumbnail ?? "") + (scene.note ?? "") + scene.autoRestart).join("|");
  const parts = [state.activeMe, arranging, arranging ? selected : "", bankOf(me), arrangementText(arrangement()), (me.dsks ?? []).length, JSON.stringify(state.groups), scenes];
  return parts.join("#");
}

/** Builds the grid or arrange again when what it shows changed; not while a tile is dragged or a bank renamed. */
function buildView(state: UiState, me: Me): void {
  const from = gridBuiltFrom(state, me);
  const renaming = document.activeElement?.classList.contains("bname");
  if (!needsBuild(from) || drag || renaming) return;
  built(from);
  if (arranging) buildArrange(me);
  else {
    buildGrid(me);
    byId("hint").textContent = "";
  }
}

/** Draws a state from the show. */
function render(state: UiState): void {
  syncSelected(state);
  settleArrangement(state);
  renderMes(state);
  const me = state.mes[state.activeMe];
  if (!me) return;
  byId("editall").hidden = !state.editor;
  byId("arrange").hidden = !arranging;
  byId("deck").hidden = byId("desk").hidden = arranging;
  buildView(state, me);
  const mixing = me.transitionPosition != null;
  tally(state, me);
  renderKeys(me);
  renderBeat(state.beat);
  renderStrip(state);
  byId("arrangebtn").classList.toggle("on", arranging);
  byId("auto").classList.toggle("lit", mixing);
  byId("autobar").style.width = mixing ? `${me.transitionPosition! * 100}%` : "0";
  renderBrightness(me.brightness ?? 1);
  renderSurface(state.surface);
  renderFaders(state.surface);
  renderMore(state, me);
}

byId("cut").onclick = () => act("cut");
byId("auto").onclick = () => act("auto");
// (an on-screen keyboard pushes the page up; it stays there without this)
document.addEventListener("focusout", () => scrollTo(0, 0));
/** Switches between the grid and arrange. */
function switchArrange(): void {
  toggleArrange();
  closeFlyout();
  if (state) render(state);
}
byId("arrangebtn").onclick = switchArrange;

/** keys to actions on the active ME */
const KEY_ACTIONS: Record<string, Action> = { " ": "auto", c: "cut", "+": "rate+", "=": "rate+", "-": "rate-", s: "rescan", o: "output", f: "fullscreen" };

/** Keys, for a keyboard (or an iPad keyboard). */
function onKey(ev: KeyboardEvent, state: UiState): void {
  const key = ev.key;
  if (key === "Escape" && flyoutButton) return closeFlyout();
  if (key === "Escape" && selected) return select(null);
  if (key === "PageDown" || key === "PageUp") {
    ev.preventDefault();
    showBank(bankOf(state.mes[state.activeMe]) + (key === "PageDown" ? 1 : -1));
    return;
  }
  if (key === "Tab") {
    ev.preventDefault();
    act("me", { me: (state.activeMe + 1) % state.mes.length });
    return;
  }
  // 1-9: the visible PVW buttons as numbered on the page (with ctrl / cmd: to PGM)
  if (/^[1-9]$/.test(key)) {
    const i = sceneOrder[Number(key) - 1];
    if (i !== undefined) act(ev.ctrlKey || ev.metaKey ? "program" : "cue", { id: state.scenes[i].id });
    ev.preventDefault();
    return;
  }
  if (key.toLowerCase() === "d" && !ev.ctrlKey && !ev.metaKey) {
    // automix on (every 16 beats, AUTO) or off
    const on = state.mes[state.activeMe]?.automix;
    message({ automix: { me: null, automix: on ? null : { gap: { every: 16 }, take: "auto" } } });
    return;
  }
  const action = KEY_ACTIONS[key.toLowerCase()];
  if (action && !ev.ctrlKey && !ev.metaKey) {
    ev.preventDefault();
    act(action);
  }
}
document.addEventListener("keydown", (ev) => {
  const typing = ["INPUT", "SELECT"].includes((ev.target as Element).tagName);
  if (state && !typing) onKey(ev, state);
});

// drop the PIN from the address bar (the cookie holds it now)
if (location.search.includes("pin=")) history.replaceState(null, "", "/");
start(render);
