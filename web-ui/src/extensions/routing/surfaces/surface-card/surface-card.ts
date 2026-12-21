import type { Surface } from "../../../../generated/index.ts";
import { classes, html, svg } from "../../../../hosts/dom/dom.ts";
import { nameField } from "../../../../hosts/widgets/widgets.ts";
import type { BoardContext, CardContext } from "../../board/board.ts";
import { sourceName } from "../../model/outputs/names.ts";
import { findOutput } from "../../model/plan/plan.ts";
import { findSurface, outputsOn, surfaceKey } from "../../model/plan/surfaces.ts";
import { sourceColor } from "../../sources/source-color.ts";
import { cornerAt, CORNERS } from "../geometry/section.ts";
import { pictureOf, sectionsOf } from "../sections-of.ts";
import "./surface-card.css";

/** A tap inside the card that is not one on the card. */
const notOnTheCard = (event: Event) => event.stopPropagation();

/** A surface's card on the board: small, its name, its input and how many outputs (the wires pass beside it); a tap opens it: the ME's
 *  size, a small picture with its outputs' sections, and arrange, route, remove. While an output is chosen, a tap on it puts the
 *  output on the surface. */
export function surfaceCard(context: CardContext, surface: Surface): HTMLElement {
  const { model } = context;
  const isChosen = model.selected === surfaceKey(surface.id);
  const isTarget = !!findOutput(model.draft, model.selected);
  const isOpen = context.isOpen(surface.id) || isChosen;
  const look = classes(
    "surface-card",
    !isOpen && "surface-card--small",
    isChosen && "surface-card--chosen",
    isTarget && "surface-card--target",
    isChanged(context, surface) && "surface-card--changed",
  );
  const count = outputsOn(model.draft, surface.id).length;
  const outputs = count === 1 ? "1 output" : `${count} outputs`;
  const style = { "--source-color": sourceColor(model.draft, surface) };
  // (with an output chosen a tap puts it on the surface; else it opens or closes the card)
  const tapped = () => (isTarget ? model.routeToSurface(surface.id) : context.toggleOpen(surface.id));
  if (!isOpen) {
    return html`<div class=${look} style=${style} data-surface=${surface.id} title="Open" onclick=${tapped}>
      <b class="surface-card__label">${surface.name || "Surface"}</b>
      <span class="surface-card__small-facts"><span class="surface-card__dot"></span>${sourceName(surface, " · ")} · ${outputs}</span>
    </div>`;
  }
  return html`<div class=${look} style=${style} data-surface=${surface.id} onclick=${tapped}>${openCard(context, surface, { isChosen, outputs })}</div>`;
}

/** Changed since the routing in effect. */
function isChanged({ model }: CardContext, surface: Surface): boolean {
  const was = findSurface(model.applied, surface.id);
  return !was || was.name !== surface.name || was.me !== surface.me || was.feed !== surface.feed;
}

/** What an open card shows: its name to edit, its input, the picture, the ME's size, and arrange, route, remove. */
function openCard(context: CardContext, surface: Surface, { isChosen, outputs }: { isChosen: boolean; outputs: string }): Element[] {
  const { model } = context;
  const act = (does: () => void) => (event: Event) => {
    event.stopPropagation();
    does();
  };
  const name = nameField(surface.name, "Surface", (text) => model.renameSurface(surface.id, text));
  name.classList.add("surface-card__name");
  const { width, height } = pictureOf(model.draft, surface.id);
  return [
    html`<div class="surface-card__row">
      <span class="surface-card__title" onclick=${notOnTheCard}>${name}</span>
      <span class="surface-card__source"><span class="surface-card__dot"></span>${sourceName(surface, " · ")}</span>
    </div>`,
    picture(context, surface),
    html`<div class="surface-card__facts">ME ${width}×${height} · ${outputs}</div>`,
    html`<div class="surface-card__row">
      <button class="surface-card__button" onclick=${act(() => context.arrange(surface.id))}>arrange</button>
      <button class=${classes("surface-card__button", isChosen && "surface-card__button--on")} onclick=${act(() => model.toggleSelected(surfaceKey(surface.id)))}>${isChosen ? "tap a feed…" : "route"}</button>
      <button class="surface-card__button surface-card__button--remove" onclick=${act(() => model.removeSurface(surface.id))}>✕ remove</button>
    </div>`,
  ];
}

/** The ME's picture, what is on program in it, and the sections of the outputs in their colours. */
function picture({ model, programPicture }: BoardContext, surface: Surface): SVGElement {
  const { width, height } = pictureOf(model.draft, surface.id);
  const sections = model.info ? sectionsOf(model.draft, model.info, surface.id) : [];
  const thumbnail = programPicture(surface.me);
  const outlines = sections.map(({ section, color }) => {
    const points = CORNERS.map((corner) => cornerAt(section, corner)).map(({ x, y }) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
    return svg`<polygon class="surface-card__section" points=${points} stroke=${color} fill=${color} vector-effect="non-scaling-stroke" />`;
  });
  return svg`<svg class="surface-card__picture" viewBox=${`0 0 ${width} ${height}`} preserveAspectRatio="xMidYMid meet">
    <rect class="surface-card__ground" width=${width} height=${height} />
    ${thumbnail ? svg`<image class="surface-card__thumbnail" href=${thumbnail} width=${width} height=${height} preserveAspectRatio="xMidYMid slice" />` : null}
    ${outlines}
  </svg>`;
}
