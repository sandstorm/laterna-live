import type { Me, Scene } from "../../generated/index.ts";
import { nameOf } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import { rowsBadge } from "./model/arrange-edits.ts";
import type { Place } from "./model/slots.ts";
import "./tile.css";

export interface TileOptions {
  readonly me: Me;
  readonly scene: Scene;
  /** Where in the banks; null: among the scenes below them. */
  readonly at: Place | null;
  readonly look?: TileLook | false;
  grab(event: PointerEvent): void;
}

/** "in-banks": a scene below that has a place already; "apc-end": the last column the APC has. */
export type TileLook = "in-banks" | "apc-end";

/** A scene's tile, to be dragged. */
export function sceneTile({ state }: Show, { me, scene, at, look, grab }: TileOptions): HTMLElement {
  const name = nameOf(state, scene.id);
  const badge = rowsBadge(state, me, scene);
  const picture = scene.thumbnail ? `background-image: url("${scene.thumbnail}");` : null;
  return html`<div class=${classes("tile", scene.id === state.show.selected && "tile--selected", look && `tile--${look}`)} style=${picture} data-id=${scene.id} title=${name}
      data-bank=${at?.bank ?? null} data-column=${at?.column ?? null} onpointerdown=${grab}>
    <span class="tile__name">${name}</span>
    ${badge ? html`<i class=${classes("tile__badge", badge === "off" && "tile__badge--off")}>${badge}</i>` : null}
  </div>`;
}

/** A free place in a bank: tapped, the selected scene goes there. */
export function freeTile(at: Place, look: TileLook | false, put: () => void): HTMLElement {
  return html`<div class=${classes("tile tile--free", look && `tile--${look}`)} data-bank=${at.bank} data-column=${at.column} onclick=${put}></div>`;
}
