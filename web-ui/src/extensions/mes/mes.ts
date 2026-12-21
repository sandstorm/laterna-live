import { classes, html, morphChildren } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { meCard } from "./me-card.ts";
import "./mes.css";

/** The MEs, one of them the active one: buttons at the grid's right, and in the top bar a button that shows what is on air
 *  and next on each and how they play. */
export const mes: Extension = {
  id: "mes",
  activate({ show, window, actions, subscriptions }) {
    const name = html`<span></span>`;
    const cards = html`<div class="me-cards"></div>`;
    const buttons = html`<div class="me-buttons__list"></div>`;
    const activate = (me: number) => show.send({ do: "activeMe", me });
    const drawCards = () => {
      const { live, show: { activeMe } } = show.state;
      morphChildren(cards, live.mes.map((me, i) => meCard(show.state, me, {
        isActive: i === activeMe,
        choose: () => {
          activate(i);
          window.closeFlyout();
        },
        showHealth: () => window.openMenu(),
      })));
    };
    const open = () => {
      drawCards();
      window.openFlyout(opener, cards);
    };
    const hint = "the MEs: what is on air and next, how they play; a tap makes one the active one";
    const opener = html`<button class="me-opener opens" title=${hint} onclick=${open}><small class="me-opener__label">ME</small>${name}</button>`;
    let drawnFrom = "";
    const drawButtons = () => {
      const { live, show: { activeMe } } = show.state;
      const from = JSON.stringify([activeMe, live.mes.map((me) => me.name)]);
      if (from === drawnFrom) return;
      drawnFrom = from;
      name.textContent = show.activeMe.name;
      morphChildren(buttons, live.mes.map((me, i) => html`<button class=${classes("me-buttons__button", i === activeMe && "me-buttons__button--active")} title=${me.name} onclick=${() => activate(i)}>${me.name}</button>`));
    };
    const draw = () => {
      drawButtons();
      if (cards.isConnected) drawCards();
    };
    subscriptions.push(
      window.addTo("topbar", opener, 10),
      window.addTo("side", html`<div class="me-buttons"><span class="me-buttons__label">ME</span>${buttons}</div>`, 10),
      show.onDidChange(["show", "live"], draw),
      actions.register("mes.next", () => activate((show.state.show.activeMe + 1) % show.state.live.mes.length)),
      actions.registerKey({ key: "tab", action: "mes.next", when: () => window.takesShowKeys }),
    );
    draw();
  },
};
