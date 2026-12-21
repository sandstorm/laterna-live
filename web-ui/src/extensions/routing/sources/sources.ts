import type { Outputs, SetupMe } from "../../../generated/index.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import type { BoardContext } from "../board/board.ts";
import { feedsOf, type FeedInfo } from "../model/outputs/feeds.ts";
import { MULTIVIEW, sourceKey, type Source } from "../model/outputs/output.ts";
import { USUAL_DSKS } from "../model/mes/me-edits.ts";
import { findOutput } from "../model/plan/plan.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import { sourceColor } from "./source-color.ts";
import "./sources.css";

/** An ME's card: its name and size, its settings, its feeds to tap. */
export function meCard({ model, changes }: BoardContext, info: Outputs, me: SetupMe): HTMLElement {
  return html`<div class="source-card" style=${{ "--source-color": sourceColor(info, { me: me.name }) }}>
    <div class="source-card__head">
      <div><span class="source-card__name">${me.name}</span><span class="source-card__size">${me.size[0]}×${me.size[1]}</span></div>
      ${info.show ? html`<button class="source-card__settings" onclick=${() => changes.openMeSettings(me)}>settings</button>` : null}
    </div>
    <div class="source-card__feeds">${feedsOf(me.dsks ?? USUAL_DSKS).map((feed) => feedButton(model, { me: me.name, feed: feed.id }, feed))}</div>
  </div>`;
}

/** The multiview's card: it is one source, without feeds. */
export function multiviewCard(model: RoutingModel, error: string | null): HTMLElement {
  const label = { label: "MULTIVIEW", description: "every ME's program and preview", layers: null };
  return html`<div class="source-card source-card--multiview"><div class="source-card__feeds source-card__feeds--alone">${feedButton(model, MULTIVIEW, label)}</div>
    ${error ? html`<div class="source-card__error">cannot be drawn: ${error}</div>` : null}
  </div>`;
}

/** Tapped, the chosen output shows it. */
function feedButton(model: RoutingModel, source: Source, { label, description, layers }: Pick<FeedInfo, "label" | "description"> & { layers: FeedInfo["layers"] | null }): HTMLElement {
  const isUsed = model.draft.routes.some((route) => route.open && sourceKey(route) === sourceKey(source));
  const chosen = findOutput(model.draft, model.selected);
  const isTarget = chosen !== undefined;
  return html`<button class=${classes("feed", isUsed && "feed--used", isTarget && "feed--target")} data-source=${sourceKey(source)} onclick=${() => model.routeTo(source)}>
    <div><b class="feed__label">${label}</b><br><small class="feed__description">${description}</small></div>
    ${layers ? layersPicture(layers) : MULTIVIEW_PICTURE()}
  </button>`;
}

function layersPicture(layers: FeedInfo["layers"]): HTMLElement {
  const isTransparent = !layers.includes("background");
  return html`<div class=${classes("feed__picture", isTransparent && "feed__picture--transparent")}>${layers.map((layer) => html`<i class=${`feed__layer feed__layer--${layer}`}></i>`)}</div>`;
}

const MULTIVIEW_PICTURE = () => html`<div class="feed__picture feed__picture--tiles">${[1, 2, 3, 4].map(() => html`<i class="feed__tile"></i>`)}</div>`;
