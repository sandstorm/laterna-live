import type { Clip, UiState } from "../../../generated/index.ts";
import { nameOf, sceneById } from "../../../core/scenes/scenes.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import { isInside } from "../model/values/keyframes.ts";
import "./clip.css";

/** How a clip is drawn. */
export interface ClipLook {
  readonly isSelected: boolean;
  readonly isLocked: boolean;
  /** Seconds as a width. */
  px(seconds: number): string;
}

/** A clip on its track: its scene's picture and name, its fades, the moments of its keyframes, and what is
 *  dragged to change it (`data-part`). */
export function clipBox(state: UiState, clip: Clip, { isSelected, isLocked, px }: ClipLook): HTMLElement {
  const scene = sceneById(state, clip.scene);
  const label = labelOf(state, clip);
  const look = classes("clip", isSelected && "clip--selected", !scene && "clip--missing", isLocked && "clip--locked");
  const picture = scene?.thumbnail ? { backgroundImage: `url("${scene.thumbnail}")` } : {};
  return html`<div class=${look} data-clip=${clip.id} title=${scene ? label : `${clip.scene}: not in the show`} style=${{ left: px(clip.start), width: px(clip.length), ...picture }}>
    ${clip.fade > 0 ? html`<i class="clip__fade" style=${{ width: px(clip.fade) }}></i>` : null}
    ${clip.fadeOut > 0 ? html`<i class="clip__fade clip__fade--out" style=${{ width: px(clip.fadeOut) }}></i>` : null}
    <b class="clip__name">${label}</b>
    ${keyframeMoments(clip).map((at) => html`<i class="clip__keyframe" style=${{ left: px(at) }}></i>`)}
    <i class="clip__edge clip__edge--start" data-part="start"></i><i class="clip__edge clip__edge--end" data-part="end"></i>
    ${clip.dissolve ? null : html`<i class="clip__fade-handle" data-part="fade" style=${{ left: px(clip.fade) }}></i>`}
    <i class="clip__fade-handle clip__fade-handle--out" data-part="fadeOut" style=${{ right: px(clip.fadeOut) }}></i>
  </div>`;
}

/** Its scene and preset; *: it sets values itself. */
function labelOf(state: UiState, clip: Clip): string {
  const isOwn = Object.keys(clip.values ?? {}).length > 0;
  return `${nameOf(state, clip.scene)}${clip.preset ? ` ${clip.preset}` : ""}${isOwn ? " *" : ""}`;
}

function keyframeMoments(clip: Clip): number[] {
  const moments = Object.values(clip.keyframes ?? {}).flatMap((keyframes) => keyframes.map(({ at }) => at.toFixed(2)));
  return [...new Set(moments)].map(Number).filter((at) => isInside(clip, at));
}
