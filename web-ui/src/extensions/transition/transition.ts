import type { Show } from "../../core/show/show.ts";
import type { Extension, ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { html } from "../../hosts/dom/dom.ts";
import { onPress, stepper } from "../../hosts/widgets/widgets.ts";
import "./transition.css";

/** What puts the preview on air: CUT, AUTO with its rate (also in the menu) and how far it is, and KEEP COLOURS. */
export const transition: Extension = {
  id: "transition",
  activate({ show, window, actions, subscriptions }) {
    const cut = html`<button class="side-button take-button">CUT</button>`;
    onPress(cut, () => actions.run("transition.cut"));
    const auto = autoButton(show, () => actions.run("transition.auto"));
    const keepColors = keepColorsButton(show);
    const menuRate = html`<span></span>`;
    const rate = stepper(html`<span>AUTO ${menuRate}</span>`, { less: () => actions.run("transition.rateDown"), more: () => actions.run("transition.rateUp") });
    const draw = () => {
      auto.draw();
      keepColors.draw();
      menuRate.textContent = rateText(show);
    };
    subscriptions.push(
      window.addTo("side", keepColors.element, 40),
      window.addTo("side", cut, 70),
      window.addTo("side", auto.element, 80),
      window.addTo("menu", rate, 20),
      show.onDidChange(["show", "live"], draw),
      actions.register("transition.cut", () => show.sendToMe({ do: "cut" })),
      actions.register("transition.auto", () => show.sendToMe({ do: "auto" })),
      actions.register("transition.rateUp", () => show.sendToMe({ do: "rateUp" })),
      actions.register("transition.rateDown", () => show.sendToMe({ do: "rateDown" })),
      ...keys({ window, actions }),
    );
    draw();
  },
};

/** Space: AUTO, C: CUT, + (or =, the same key without Shift) and −: AUTO's rate. */
function keys({ window, actions }: Pick<ExtensionContext, "window" | "actions">) {
  const when = () => window.takesShowKeys;
  const byKey = { " ": "transition.auto", c: "transition.cut", "+": "transition.rateUp", "=": "transition.rateUp", "-": "transition.rateDown" };
  return Object.entries(byKey).map(([key, action]) => actions.registerKey({ key, action, when }));
}

/** AUTO: red while it runs, with a bar of how far it is. */
function autoButton(show: Show, act: () => void) {
  const rate = html`<small class="side-button__note"></small>`;
  const progress = html`<span class="take-button__progress"></span>`;
  const element = html`<button class="side-button take-button">AUTO${rate}${progress}</button>`;
  onPress(element, act);
  const draw = () => {
    const { transitionPosition } = show.activeMe;
    rate.textContent = rateText(show);
    element.classList.toggle("take-button--mixing", transitionPosition != null);
    progress.style.width = `${(transitionPosition ?? 0) * 100}%`;
  };
  return { element, draw };
}

/** KEEP COLOURS: marked while the ME keeps them, or waits for a scene that has some. */
function keepColorsButton(show: Show) {
  const waits = html`<small class="side-button__note"></small>`;
  const toggle = () => show.sendToMe({ do: "keepColors", on: show.activeMe.keepsColors === "off" });
  const hint = "every background takes the colours of the one on air, also after the next CUT or AUTO; a colour changed meanwhile changes all of them";
  const element = html`<button class="side-button" title=${hint} onclick=${toggle}>KEEP COLOURS${waits}</button>`;
  const draw = () => {
    const { keepsColors } = show.activeMe;
    element.classList.toggle("side-button--on", keepsColors !== "off");
    waits.textContent = keepsColors === "waiting" ? "waits for colours" : "";
  };
  return { element, draw };
}

function rateText(show: Show): string {
  return `${show.activeMe.transitionRate.toFixed(2)} s`;
}
