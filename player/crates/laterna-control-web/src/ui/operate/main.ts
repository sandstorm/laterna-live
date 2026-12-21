// Operate: draws every state the show sends; the keys for a keyboard.
import { byId, sortedJson } from "../common.ts";
import type { Command, Me, UiState } from "../generated/index.ts";
import { state, onActiveMe, send, start } from "./link.ts";
import { arrangement } from "./arrangement.ts";
import { lookOf } from "./looks.ts";
import { bankOf, showBank } from "./banks.ts";
import { settle } from "./changes.ts";
import { keepSelection, select, selected } from "./selection.ts";
import { ui } from "./ui.ts";
import { renderMes } from "./mes.ts";
import { buildGrid, tally, sceneOrder } from "./grid.ts";
import { syncPages } from "./pages.ts";
import { buildArrange } from "./arrange.ts";
import { drag } from "./arrange-drag.ts";
import { renderStrip } from "./strip.ts";
import { renderBeat } from "./beat.ts";
import { renderBrightness, renderSurface, renderFaders } from "./brightness.ts";
import { renderAutomix, toggleAutomix } from "./automix.ts";
import { fullscreen, renderKeys, renderMore, toggleOutputWindow } from "./more.ts";
import { closeFlyout } from "./flyout.ts";
import "./awake.ts";
import "./divider.ts";

/** What the grid (or arrange) is built from: what is on air only colours its buttons, so a take never builds it. */
function gridBuiltFrom(state: UiState, me: Me): string {
  const scenes = state.scenes.map((scene) => scene.id + (scene.thumbnail ?? "") + (scene.note ?? "") + scene.autoRestart + JSON.stringify(lookOf(scene))).join("|");
  // (the grid has every bank: another one only scrolls it, pages.ts)
  const parts = [state.activeMe, ui.arranging, ...(ui.arranging ? [selected(), bankOf(me), ui.resetAsked] : []), sortedJson(arrangement()), (me.dsks ?? []).length, JSON.stringify(state.groups), scenes];
  return parts.join("#");
}

/** Builds the grid or arrange again when what it shows changed; not while a tile is dragged or a bank
 *  renamed. */
function buildView(state: UiState, me: Me): void {
  const from = gridBuiltFrom(state, me);
  const renaming = document.activeElement?.classList.contains("bname");
  if (from === ui.viewFrom || drag || renaming) return;
  ui.viewFrom = from;
  if (ui.arranging) buildArrange(me);
  else {
    buildGrid(me);
    byId("hint").textContent = "";
  }
}

/** Draws a state from the show. */
function render(state: UiState): void {
  settle(state);
  keepSelection(state);
  renderMes(state);
  const me = state.mes[state.activeMe];
  if (!me) return;
  byId("editall").hidden = !state.editor;
  byId("arrange").hidden = !ui.arranging;
  byId("deck").hidden = byId("desk").hidden = ui.arranging;
  buildView(state, me);
  const mixing = me.transitionPosition != null;
  tally(state, me);
  renderKeys(me);
  renderBeat(state.beat);
  renderStrip(state);
  byId("arrangebtn").classList.toggle("on", ui.arranging);
  byId("auto").classList.toggle("lit", mixing);
  byId("autobar").style.width = mixing ? `${me.transitionPosition! * 100}%` : "0";
  renderBrightness(me.brightness ?? 1);
  renderSurface(state.surface);
  renderFaders(state.surface);
  renderMore(state, me);
  renderAutomix(state, me);
  // last: it measures the page, which shows what is on air again by now (a build draws the buttons without it)
  syncPages();
}

byId("cut").onclick = () => send(onActiveMe({ do: "cut" }));
byId("auto").onclick = () => send(onActiveMe({ do: "auto" }));
// (an on-screen keyboard pushes the page up; it stays there without this)
document.addEventListener("focusout", () => scrollTo(0, 0));
/** Switches between the grid and arrange. */
function switchArrange(): void {
  ui.arranging = !ui.arranging;
  closeFlyout();
  if (state) render(state);
}
byId("arrangebtn").onclick = switchArrange;

/** keys to commands, most of them for the active ME */
const KEY_COMMANDS: Record<string, () => Command> = {
  " ": () => onActiveMe({ do: "auto" }),
  c: () => onActiveMe({ do: "cut" }),
  "+": () => onActiveMe({ do: "rateUp" }),
  "=": () => onActiveMe({ do: "rateUp" }),
  "-": () => onActiveMe({ do: "rateDown" }),
  s: () => ({ do: "rescan" }),
  o: toggleOutputWindow,
  f: fullscreen,
};

/** Keys, for a keyboard (or an iPad keyboard). */
function onKey(ev: KeyboardEvent, state: UiState): void {
  const key = ev.key;
  if (key === "Escape" && ui.flyoutButton) return closeFlyout();
  if (key === "Escape" && selected()) return select(null);
  if (key === "PageDown" || key === "PageUp") {
    ev.preventDefault();
    showBank(bankOf(state.mes[state.activeMe]) + (key === "PageDown" ? 1 : -1));
    return;
  }
  if (key === "Tab") {
    ev.preventDefault();
    send({ do: "activeMe", me: (state.activeMe + 1) % state.mes.length });
    return;
  }
  // 1-9: the visible PVW buttons as numbered on the page (with ctrl / cmd: to PGM)
  if (/^[1-9]$/.test(key)) {
    const i = sceneOrder(state.mes[state.activeMe])[Number(key) - 1];
    const scene = i !== undefined ? state.scenes[i].id : undefined;
    if (scene !== undefined) send(onActiveMe(ev.ctrlKey || ev.metaKey ? { do: "program", scene } : { do: "cue", scene }));
    ev.preventDefault();
    return;
  }
  if (key.toLowerCase() === "d" && !ev.ctrlKey && !ev.metaKey) {
    toggleAutomix();
    return;
  }
  const command = KEY_COMMANDS[key.toLowerCase()];
  if (command && !ev.ctrlKey && !ev.metaKey) {
    ev.preventDefault();
    send(command());
  }
}
document.addEventListener("keydown", (ev) => {
  const typing = ["INPUT", "SELECT"].includes((ev.target as Element).tagName);
  if (state && !typing) onKey(ev, state);
});

// drop the PIN from the address bar (the cookie holds it now)
if (location.search.includes("pin=")) history.replaceState(null, "", "/");
start(render);
