import type { Automix, Gap, Take } from "../../generated/index.ts";
import { sameJson } from "../../core/json/json.ts";
import type { Show } from "../../core/show/show.ts";
import { fragment, html, morphChildren } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { segmented, type Choices } from "../../hosts/widgets/widgets.ts";
import { beatsOf, GAPS, LastTakes, sameGap } from "./model/gaps.ts";

/** AUTOMIX: the active ME puts on another scene by itself, on the beat. Its button opens the settings: it is switched on
 *  and off there too, never with a single tap or key. */
export const automix: Extension = {
  id: "automix",
  activate({ show, window, actions, subscriptions }) {
    const beats = html`<small class="side-button__note"></small>`;
    const hint = "another scene by itself, on the beat: how often, and with CUT or AUTO (key D)";
    const button = html`<button class="side-button opens" title=${hint} onclick=${() => actions.run("automix.open")}>AUTOMIX${beats}</button>`;
    const panel = html`<div></div>`;
    const lastTakes = new LastTakes();
    let drawnFrom: Automix | null | undefined;
    const draw = () => {
      const { name, automix: now } = show.activeMe;
      lastTakes.remember(name, now);
      if (drawnFrom !== undefined && sameJson(drawnFrom, now)) return;
      drawnFrom = now;
      button.classList.toggle("side-button--on", now !== null);
      beats.textContent = now ? `${beatsOf(now.gap)} beats` : "off";
      morphChildren(panel, settings(show, lastTakes));
    };
    subscriptions.push(
      window.addTo("side", button, 30),
      show.onDidChange(["show", "live"], draw),
      actions.register("automix.open", () => window.openFlyout(button, panel)),
      actions.registerKey({ key: "d", action: "automix.open", when: () => window.takesShowKeys }),
    );
    draw();
  },
};

const TAKES: Choices<Take> = [["cut", "CUT"], ["auto", "AUTO"], ["random", "CUT or AUTO"]];

/** How often, and how it takes (that only while it is on). */
function settings(show: Show, lastTakes: LastTakes): DocumentFragment {
  const now = show.activeMe.automix;
  const run = (next: Automix | null) => show.sendToMe({ do: "automix", automix: next });
  const gaps: Choices<Gap | null> = GAPS.map((gap) => [gap, gap && "random" in gap ? `${beatsOf(gap)} random` : beatsOf(gap)]);
  const chosen = GAPS.find((gap) => sameGap(gap, now?.gap ?? null));
  const takes = segmented<Take | null>(TAKES, now?.take ?? null, (take) => {
    const running = show.activeMe.automix;
    if (running && take) run({ ...running, take });
  });
  for (const button of takes.querySelectorAll("button")) button.disabled = !now;
  return fragment`
    <h4>Another scene by itself, every … beats</h4>${segmented<Gap | null | undefined>(gaps, chosen, (gap) => run(lastTakes.withGap(show.activeMe.name, gap ?? null)))}
    <h4>Taken with</h4>${takes}
  `;
}
