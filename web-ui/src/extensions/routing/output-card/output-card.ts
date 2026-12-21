import type { Outputs } from "../../../generated/index.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import { nameField } from "../../../hosts/widgets/widgets.ts";
import type { BoardContext } from "../board/board.ts";
import type { OutputOrder } from "../board/output-order.ts";
import { connectorsOf, deckLinkNotes, parseDeckLink } from "../model/outputs/decklink.ts";
import { ownTitle, sourceName, titleOf } from "../model/outputs/names.ts";
import { outputKey, type OutputRoute } from "../model/outputs/output.ts";
import { findOutput, sameRoute } from "../model/plan/plan.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import { findSurface } from "../model/plan/surfaces.ts";
import { sourceColor } from "../sources/source-color.ts";
import { outputColor } from "../surfaces/sections-of.ts";
import { deckLinkMenus } from "./decklink-menus.ts";
import { trimControl } from "./trim-control.ts";
import { windowMenus } from "./window-menus.ts";
import "./output-card.css";

/** A tap inside the card that is not one on the card. */
const notOnTheCard = (event: Event) => event.stopPropagation();

interface CardOf {
  readonly info: Outputs;
  readonly route: OutputRoute;
  readonly order: OutputOrder;
}

/** An output's card: its grip, what it shows (a feed or a surface), IDENTIFY, remove, ON / OFF, whether it is down, its settings, its
 *  brightness. A tap on it chooses it: the next feed or surface tapped goes to it. */
export function outputCard(context: BoardContext, { info, route, order }: CardOf): HTMLElement {
  const { model } = context;
  const key = outputKey(route);
  const was = findOutput(model.applied, key);
  const down = model.errorOf(key);
  const look = classes(
    "output-card",
    model.selected === key && "output-card--chosen",
    !route.open && "output-card--off",
    isChanged(was, route) && "output-card--changed",
    down && "output-card--down",
    order.dragged === key && "output-card--dragged",
  );
  const color = outputColor(model.draft, route) ?? sourceColor(model.draft, route);
  return html`<div class=${look} style=${{ "--source-color": color }} data-output=${key} onclick=${() => model.toggleSelected(key)}>
    <span class="output-card__grip" title="Drag: order" onpointerdown=${(event: PointerEvent) => order.drag(event, key)} onclick=${notOnTheCard}>≡</span>
    ${head(context, info, route)}
    ${down ? downBox(model, down) : null}
    <div class="output-card__settings" onclick=${notOnTheCard}>${settings(context, info, route)}</div>
    ${route.multiview ? null : fading(model, route)}
    ${route.decklink === undefined ? null : deckLinkFacts(model, route)}
  </div>`;
}

/** What it is, what it shows, and its buttons. */
function head({ model, changes, testImage }: BoardContext, info: Outputs, route: OutputRoute): HTMLElement {
  const key = outputKey(route);
  const { icon, what } = titleOf(route, info);
  const rename = (name: string) => model.change(key, { name: name || undefined });
  const name = nameField(route.name ?? "", ownTitle(route, info).name, rename);
  name.classList.add("output-card__name");
  name.title = "what you call it: here and in its test image";
  const act = (does: () => void) => (event: Event) => {
    event.stopPropagation();
    does();
  };
  const identify = (event: PointerEvent) => {
    event.preventDefault();
    testImage.hold(key);
  };
  const noMenu = (event: Event) => event.preventDefault();
  // (without windows there is nothing to open)
  const canSwitch = !route.window || info.windowMode === "windows";
  // (one that is not on yet has nowhere to show it)
  const canIdentify = findOutput(model.applied, key)?.open && !model.errorOf(key);
  const noFade = route.ftb ? "" : " · no FTB";
  return html`<div class="output-card__row">
    <div class="output-card__icon">${icon}</div>
    <div class="output-card__title"><span onclick=${notOnTheCard}>${name}</span><small class="output-card__what">${what}</small></div>
    <span class="output-card__source"><span class="output-card__dot"></span>${shownBy(model, route)}${noFade}</span>
    <button class="output-card__button" onclick=${act(() => model.toggleSelected(key))}>${model.selected === key ? "tap a feed…" : "route"}</button>
    <button class="output-card__button output-card__button--identify" title=${IDENTIFY_HINT} disabled=${!canIdentify}
      onpointerdown=${identify} onclick=${notOnTheCard} oncontextmenu=${noMenu}>IDENTIFY</button>
    <button class="output-card__button output-card__button--remove" onclick=${act(() => void changes.remove(key))}>✕ remove</button>
    ${canSwitch ? switchButton(!!route.open, act(() => void changes.switch(key, !route.open))) : null}
  </div>`;
}

function isChanged(was: OutputRoute | undefined, route: OutputRoute): boolean {
  return !was || !sameRoute(was, route);
}

/** What it shows: "LED · PROGRAM", or the surface it is on. */
function shownBy({ draft }: RoutingModel, route: OutputRoute): string {
  const surface = findSurface(draft, route.surface);
  return surface ? `surface “${surface.name}”` : sourceName(route, " · ");
}

const IDENTIFY_HINT = "hold: this output shows a test image with its name, connection, size and frame rate; while all outputs show theirs, it flashes";

function switchButton(isOn: boolean, toggle: (event: Event) => void): HTMLElement {
  return html`<button class=${classes("output-card__switch", isOn && "output-card__switch--on")} title=${isOn ? "switch it off; its settings stay" : "switch it on"} onclick=${toggle}>${isOn ? "ON" : "OFF"}</button>`;
}

function downBox(model: RoutingModel, error: string): HTMLElement {
  const retry = (event: Event) => {
    event.stopPropagation();
    void model.retry();
  };
  return html`<div class="output-card__down">
    <span class="output-card__error">OUTPUT DOWN: ${error} · tried again every few seconds</span>
    <button class="output-card__retry" title="an ME's DeckLink outputs restart together: black for about a second" disabled=${model.isRetrying} onclick=${retry}>try now</button>
  </div>`;
}

/** Its menus. */
function settings(context: BoardContext, info: Outputs, route: OutputRoute): HTMLElement[] {
  if (route.decklink !== undefined) return deckLinkMenus(context.model, info, { key: outputKey(route), spec: parseDeckLink(route.decklink) });
  return route.window && info.windowMode === "windows" ? windowMenus(context, info, route) : [];
}

function fading(model: RoutingModel, route: OutputRoute): HTMLElement {
  const setFtb = (event: Event) => model.change(outputKey(route), { ftb: (event.target as HTMLInputElement).checked });
  return html`<div class="output-card__settings output-card__settings--fading" onclick=${notOnTheCard}>
    <label class="output-card__option"><input class="output-card__checkbox" type="checkbox" checked=${!!route.ftb} onchange=${setFtb}>fades with FTB</label>
    ${trimControl(model, route)}
  </div>`;
}

/** The connectors with what each carries, and what may be wrong. */
function deckLinkFacts(model: RoutingModel, route: OutputRoute): HTMLElement[] {
  const connectors = connectorsOf(parseDeckLink(route.decklink!)).map(({ text, carries }) => html`<span class=${`output-card__connector output-card__connector--${carries}`}>${text}</span>`);
  const notes = deckLinkNotes(route, model.draft).map(({ text, wrong }) => html`<div class=${classes("output-card__note", wrong && "output-card__note--wrong")}>${text}</div>`);
  return [html`<div class="output-card__connectors">${connectors}</div>`, ...notes];
}
