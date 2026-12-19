// Operate: draws every state the show sends; the keys for a keyboard.
import { byId } from "../common.ts";
import type { Action, Me, UiState } from "../generated/index.ts";
import { state, act, start } from "./link.ts";
import { layout, layoutText, settleLayout } from "./layout.ts";
import { bankOf, showBank } from "./banks.ts";
import { arranging, toggleArrange, needsBuild, built } from "./view.ts";
import { renderMes } from "./mes.ts";
import { buildGrid, tally, sceneOrder } from "./grid.ts";
import { buildArrange, drag } from "./arrange.ts";
import { selected, select, syncSelected, renderStrip } from "./strip.ts";
import { renderBeat } from "./beat.ts";
import { renderBrightness, renderController, renderFaders } from "./master.ts";
import { renderKeys, renderMore } from "./more.ts";
import { flyoutButton, closeFlyout } from "./flyout.ts";
import "./awake.ts";

/** What the grid (or arrange) is built from: what is on air only colours its buttons, so a take never builds it. */
function gridBuiltFrom(s: UiState, me: Me): string {
  const scenes = s.entries.map((e) => e.id + (e.thumb ?? "") + (e.note ?? "") + e.restart).join("|");
  const parts = [s.active, arranging, arranging ? selected : "", bankOf(me), layoutText(layout()), (me.keys ?? []).length, JSON.stringify(s.groups), scenes];
  return parts.join("#");
}

/** Builds the grid or arrange again when what it shows changed; not while a tile is dragged or a bank renamed. */
function buildView(s: UiState, me: Me): void {
  const from = gridBuiltFrom(s, me);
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
function render(s: UiState): void {
  syncSelected(s);
  settleLayout(s);
  renderMes(s);
  const me = s.mes[s.active];
  if (!me) return;
  byId("editall").hidden = !s.editor;
  byId("arrange").hidden = !arranging;
  byId("deck").hidden = byId("desk").hidden = arranging;
  buildView(s, me);
  const mixing = me.mix !== null && me.mix !== undefined;
  tally(s, me);
  renderKeys(me);
  renderBeat(s.beat);
  renderStrip(s);
  byId("arrangebtn").classList.toggle("on", arranging);
  byId("auto").classList.toggle("lit", mixing);
  byId("autobar").style.width = mixing ? `${me.mix! * 100}%` : "0";
  renderBrightness(me.brightness ?? 1);
  renderController(s.controller);
  renderFaders(s.controller);
  renderMore(s, me);
}

byId("cut").onclick = () => act("cut");
byId("auto").onclick = () => act("auto");
// (an on-screen keyboard pushes the page up; it stays there without this)
document.addEventListener("focusout", () => scrollTo(0, 0));
byId("arrangebtn").onclick = () => {
  toggleArrange();
  closeFlyout();
  if (state) render(state);
};

/** keys to actions on the active ME */
const KEY_ACTIONS: Record<string, Action> = { " ": "auto", c: "cut", "+": "rate+", "=": "rate+", "-": "rate-", d: "automix", s: "rescan", o: "output", f: "fullscreen" };

/** Keys, for a keyboard (or an iPad keyboard). */
function onKey(ev: KeyboardEvent, s: UiState): void {
  const key = ev.key;
  if (key === "Escape" && flyoutButton) return closeFlyout();
  if (key === "Escape" && selected) return select(null);
  if (key === "PageDown" || key === "PageUp") {
    ev.preventDefault();
    showBank(bankOf(s.mes[s.active]) + (key === "PageDown" ? 1 : -1));
    return;
  }
  if (key === "Tab") {
    ev.preventDefault();
    act("me", { me: (s.active + 1) % s.mes.length });
    return;
  }
  // 1-9: the visible PVW buttons as numbered on the page (with ctrl / cmd: to PGM)
  if (/^[1-9]$/.test(key)) {
    const i = sceneOrder[Number(key) - 1];
    if (i !== undefined) act(ev.ctrlKey || ev.metaKey ? "program" : "cue", { id: s.entries[i].id });
    ev.preventDefault();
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
