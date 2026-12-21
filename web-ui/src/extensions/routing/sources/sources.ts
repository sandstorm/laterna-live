import type { MeEdit } from "../../../generated/index.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import type { BoardContext } from "../board/board.ts";
import { feedsOf, type FeedInfo } from "../model/outputs/feeds.ts";
import { MULTIVIEW, sourceKey, type Source } from "../model/outputs/output.ts";
import { sizeOf, USUAL_DSKS } from "../model/mes/me-edits.ts";
import { findOutput } from "../model/plan/plan.ts";
import { surfaceOfKey } from "../model/plan/surfaces.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import { sourceColor } from "./source-color.ts";
import "./sources.css";

/** An ME's card: its name and size, its settings (without a show.json they stay as they are), its feeds to tap. */
export function meCard({ model, changes }: BoardContext, me: MeEdit): HTMLElement {
  return html`<div class="source-card" style=${{ "--source-color": sourceColor(model.draft, { me: me.name }) }}>
    <div class="source-card__head">
      <div><span class="source-card__name">${me.name}</span><span class="source-card__size">${sizeOf(me)}</span></div>
      ${model.info?.show ? html`<button class="source-card__settings" onclick=${() => changes.openMeSettings(me.name)}>settings</button>` : null}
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
  // (a surface takes only an ME's feed)
  const isTarget = findOutput(model.draft, model.selected) !== undefined || (surfaceOfKey(model.selected) !== null && !source.multiview);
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
