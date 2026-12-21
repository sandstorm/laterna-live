import type { Outputs } from "../../../generated/index.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import { nameField } from "../../../hosts/widgets/widgets.ts";
import type { BoardContext } from "../board/board.ts";
import { connectorsOf, deckLinkNotes, parseDeckLink } from "../model/outputs/decklink.ts";
import { displayName, ownTitle, sourceName, titleOf } from "../model/outputs/names.ts";
import { isFloating, outputKey, type OutputRoute } from "../model/outputs/output.ts";
import { findOutput, freeDisplays, sameRoute } from "../model/plan/plan.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import { sourceColor } from "../sources/source-color.ts";
import { deckLinkMenus } from "./decklink-menus.ts";
import { trimControl } from "./trim-control.ts";
import "./output-card.css";

/** A tap inside the card that is not one on the card. */
const notOnTheCard = (event: Event) => event.stopPropagation();

/** An output's card: what it shows, IDENTIFY, remove, ON / OFF, whether it is down, its settings, its brightness. A tap on it
 *  chooses it: the next feed tapped goes to it. */
export function outputCard(context: BoardContext, info: Outputs, route: OutputRoute): HTMLElement {
  const { model } = context;
  const key = outputKey(route);
  const was = findOutput(model.applied, key);
  const down = model.errorOf(key);
  const look = classes(
    "output-card",
    model.selected === key && "output-card--chosen",
    !route.open && "output-card--off",
    (!was || !sameRoute(was, route)) && "output-card--changed",
    down && "output-card--down",
  );
  return html`<div class=${look} style=${{ "--source-color": sourceColor(info, route) }} data-output=${key} onclick=${() => model.toggleSelected(key)}>
    ${head(context, info, route)}
    ${down ? downBox(model, down) : null}
    <div class="output-card__settings" onclick=${notOnTheCard}>${settings(model, info, route)}</div>
    ${route.multiview ? null : fading(model, route)}
    ${route.decklink === undefined ? null : deckLinkFacts(model, info, route)}
  </div>`;
}

/** What it is, what it shows, and its buttons. */
function head({ model, testImage }: BoardContext, info: Outputs, route: OutputRoute): HTMLElement {
  const key = outputKey(route);
  const { icon, name, what } = titleOf(route, info);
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
  const canSwitch = !route.window || info.windows;
  const noFade = route.ftb || route.multiview ? "" : " · no FTB";
  return html`<div class="output-card__row">
    <div class="output-card__icon">${icon}</div>
    <div class="output-card__title">${name}<small class="output-card__what">${what}</small></div>
    <span class="output-card__source"><span class="output-card__dot"></span>${sourceName(route, " · ")}${noFade}</span>
    <button class="output-card__button" onclick=${act(() => model.toggleSelected(key))}>${model.selected === key ? "tap a feed…" : "route"}</button>
    <button class="output-card__button output-card__button--identify" title=${IDENTIFY_HINT} disabled=${!route.open || !!model.errorOf(key)}
      onpointerdown=${identify} onclick=${notOnTheCard} oncontextmenu=${noMenu}>IDENTIFY</button>
    <button class="output-card__button output-card__button--remove" onclick=${act(() => model.remove(key))}>✕ remove</button>
    ${canSwitch ? switchButton(!!route.open, act(() => model.switch(key, !route.open))) : null}
  </div>`;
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

/** Its menus and its name. */
function settings(model: RoutingModel, info: Outputs, route: OutputRoute): HTMLElement[] {
  const key = outputKey(route);
  const menus = route.decklink === undefined ? [] : deckLinkMenus(model, info, { key, spec: parseDeckLink(route.decklink) });
  if (route.window && info.windows) menus.push(displayMenu(model, info, route));
  const rename = (name: string) => model.change(key, { name: name || undefined });
  const field = nameField(route.name ?? "", ownTitle(route, info).name, rename);
  return [...menus, html`<label class="output-card__option output-card__name" title="what you call it: on this card and in its test image">name${field}</label>`];
}

/** Where a window goes: floating, or fullscreen on a display that no other output uses. */
function displayMenu(model: RoutingModel, info: Outputs, route: OutputRoute): HTMLElement {
  const key = outputKey(route);
  const free = freeDisplays(model.draft, info, key);
  // (one that is not connected now stays to be seen)
  const isGone = !isFloating(route) && !info.displays[route.display!];
  const displays = isGone ? [...free, route.display!] : free;
  const choose = (event: Event) => {
    const { value } = event.target as HTMLSelectElement;
    model.change(key, { display: value === "" ? null : Number(value) });
  };
  return html`<select class="routing__select output-card__menu" onchange=${choose}>
    <option value="" selected=${isFloating(route)}>Floating window</option>
    ${displays.map((display) => html`<option value=${display} selected=${display === route.display}>${displayName(display, info)}</option>`)}
  </select>`;
}

function fading(model: RoutingModel, route: OutputRoute): HTMLElement {
  const setFtb = (event: Event) => model.change(outputKey(route), { ftb: (event.target as HTMLInputElement).checked });
  return html`<div class="output-card__settings output-card__settings--fading" onclick=${notOnTheCard}>
    <label class="output-card__option"><input class="output-card__checkbox" type="checkbox" checked=${!!route.ftb} onchange=${setFtb}>fades with FTB</label>
    ${trimControl(model, route)}
  </div>`;
}

/** The connectors with what each carries, and what may be wrong. */
function deckLinkFacts(model: RoutingModel, info: Outputs, route: OutputRoute): HTMLElement[] {
  const connectors = connectorsOf(parseDeckLink(route.decklink!)).map(({ text, carries }) => html`<span class=${`output-card__connector output-card__connector--${carries}`}>${text}</span>`);
  const notes = deckLinkNotes(route, info, model.draft.frameRate).map(({ text, wrong }) => html`<div class=${classes("output-card__note", wrong && "output-card__note--wrong")}>${text}</div>`);
  return [html`<div class="output-card__connectors">${connectors}</div>`, ...notes];
}
