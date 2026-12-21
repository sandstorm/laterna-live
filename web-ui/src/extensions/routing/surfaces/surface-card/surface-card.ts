import type { Surface } from "../../../../generated/index.ts";
import { classes, html, svg } from "../../../../hosts/dom/dom.ts";
import { nameField } from "../../../../hosts/widgets/widgets.ts";
import type { BoardContext } from "../../board/board.ts";
import { sourceName } from "../../model/outputs/names.ts";
import { findOutput } from "../../model/plan/plan.ts";
import { findSurface, outputsOn, surfaceKey } from "../../model/plan/surfaces.ts";
import { sourceColor } from "../../sources/source-color.ts";
import { cornerAt, CORNERS } from "../geometry/section.ts";
import { pictureOf, sectionsOf } from "../sections-of.ts";
import "./surface-card.css";

/** A tap inside the card that is not one on the card. */
const notOnTheCard = (event: Event) => event.stopPropagation();

/** A surface's card on the board: its name, its input, the ME's size, a small picture with its outputs' sections, and arrange, route,
 *  remove. While an output is chosen, a tap on it puts the output on the surface. */
export function surfaceCard(context: BoardContext, surface: Surface): HTMLElement {
  const { model } = context;
  const key = surfaceKey(surface.id);
  const isChosen = model.selected === key;
  const isTarget = !!findOutput(model.draft, model.selected);
  const was = findSurface(model.applied, surface.id);
  const look = classes(
    "surface-card",
    isChosen && "surface-card--chosen",
    isTarget && "surface-card--target",
    (!was || was.name !== surface.name || was.me !== surface.me || was.feed !== surface.feed) && "surface-card--changed",
  );
  const act = (does: () => void) => (event: Event) => {
    event.stopPropagation();
    does();
  };
  const name = nameField(surface.name, "Surface", (text) => model.renameSurface(surface.id, text));
  name.classList.add("surface-card__name");
  const count = outputsOn(model.draft, surface.id).length;
  const { width, height } = pictureOf(model.draft, surface.id);
  return html`<div class=${look} style=${{ "--source-color": sourceColor(model.draft, surface) }} data-surface=${surface.id} onclick=${() => model.routeToSurface(surface.id)}>
    <div class="surface-card__row">
      <span class="surface-card__title" onclick=${notOnTheCard}>${name}</span>
      <span class="surface-card__source"><span class="surface-card__dot"></span>${sourceName(surface, " · ")}</span>
    </div>
    ${picture(context, surface)}
    <div class="surface-card__facts">ME ${width}×${height} · ${count === 1 ? "1 output" : `${count} outputs`}</div>
    <div class="surface-card__row">
      <button class="surface-card__button" onclick=${act(() => context.arrange(surface.id))}>arrange</button>
      <button class=${classes("surface-card__button", isChosen && "surface-card__button--on")} onclick=${act(() => model.toggleSelected(key))}>${isChosen ? "tap a feed…" : "route"}</button>
      <button class="surface-card__button surface-card__button--remove" onclick=${act(() => model.removeSurface(surface.id))}>✕ remove</button>
    </div>
  </div>`;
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
