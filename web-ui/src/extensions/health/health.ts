import type { Me, UiState } from "../../generated/index.ts";
import { nameOf, sceneById } from "../../core/scenes/scenes.ts";
import { fragment, html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { droppedFrames } from "./dropped-frames.ts";
import { loadChart } from "./load-chart.ts";
import { LoadHistory } from "./model/load-history.ts";
import "./health.css";

/** Does it play well? In the menu, per ME: the dropped frames and the load over the last minute, and what is wrong. */
export const health: Extension = {
  id: "health",
  activate({ show, window, subscriptions }) {
    const element = html`<div class="health"></div>`;
    const loads = new LoadHistory();
    const thisSecond = () => Math.floor(Date.now() / 1000);
    const draw = () => {
      const now = thisSecond();
      element.replaceChildren(...show.state.live.mes.map((me) => meHealth(show.state, me, { loads, now })));
    };
    const record = () => {
      for (const me of show.state.live.mes) loads.record(me, thisSecond());
      if (element.isConnected) draw();
    };
    subscriptions.push(window.addTo("menu", element, 60), show.onDidChange(["live"], record), window.onDidOpenMenu(draw));
    record();
  },
};

function meHealth(state: UiState, me: Me, { loads, now }: { loads: LoadHistory; now: number }): DocumentFragment {
  const why = reasons(state, me);
  return fragment`
    <h4>${me.name} · ${me.size[0]}×${me.size[1]} · ${me.measuredFps.toFixed(0)} fps</h4>
    <div class="health__me">
      ${droppedFrames(me)}
      ${loadChart(me, loads.lastMinute(me.name, now), now)}
      <span class="health__why" title=${why.join("\n")}>${why.join(" · ") || " "}</span>
    </div>
  `;
}

/** Why it does not play well, in words. */
function reasons(state: UiState, { displayFit, health: { paceMs, cause }, program }: Me): string[] {
  const cap = sceneById(state, program?.scene)?.look.frameRateCap;
  return [
    ...(displayFit?.fit === "uneven" ? [`uneven motion: the display refreshes at ${Math.round(displayFit.hz)} Hz, this ME sends ${Math.round(1000 / paceMs)} frames a second`] : []),
    ...(program && cap ? [`${nameOf(state, program.scene)} is set to ${cap.fps} renders a second`] : []),
    ...(cause ? [`last drop: ${cause}`] : []),
  ];
}
