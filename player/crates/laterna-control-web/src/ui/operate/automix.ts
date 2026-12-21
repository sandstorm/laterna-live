// AUTOMIX over CUT: the active ME puts on another scene by itself, on the beat. The button opens all of its settings.
import { byId, html } from "../common.ts";
import type { Automix, Gap, Me, Take, UiState } from "../generated/index.ts";
import { currentState, onActiveMe, send } from "./link.ts";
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

/** how each ME's automix ran last: on again, it goes on that way */
const lastAutomix = new Map<number, Automix>();

/** Key D: automix on the active ME as it ran last (else every 16 beats, AUTO), or off. */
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

/** The button, and the settings behind it as they are now. */
export function renderAutomix(state: UiState, me: Me): void {
  if (me.automix) lastAutomix.set(state.activeMe, me.automix);
  renderAutomixButton(me.automix ?? null);
  const gap = JSON.stringify(me.automix?.gap ?? null);
  for (const button of byId("automix").querySelectorAll<HTMLElement>("button")) button.classList.toggle("on", button.dataset.gap === gap);
  for (const button of byId("automixtake").querySelectorAll<HTMLButtonElement>("button")) {
    button.classList.toggle("on", button.dataset.take === me.automix?.take);
    button.disabled = !me.automix;
  }
}

byId("automixon").onclick = () => openFlyout(byId("flyautomix"), byId("automixon"));
byId("automix").append(
  ...GAPS.map(([label, gap]) => {
    /** this gap from now on (the take as it was), or off */
    const choose = () => setAutomix(gap && { gap, take: (automixNow() ?? lastAutomix.get(currentState().activeMe))?.take ?? "auto" });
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
