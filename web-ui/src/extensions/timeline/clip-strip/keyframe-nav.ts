import type { Param } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import type { Editor } from "../editor/editor.ts";
import { followingPreset, keyframeBeside, setsItself, valueOf } from "../model/values/clip-values.ts";
import { keyframeAt, keyframesOf, withKeyframe, withoutKeyframe } from "../model/values/keyframes.ts";
import type { ClipTarget } from "./clip-target.ts";
import "./keyframe-nav.css";

/** ‹ ◆ › ↺ under a value of the selected clip: to the keyframe before, one set here or removed, to the next one, and back to the
 *  preset. */
export function keyframeNav(editor: Editor, target: ClipTarget, param: Param): { element: HTMLElement; sync(): void } {
  const { name } = param;
  const go = (by: 1 | -1) => () => goToKeyframe(editor, target.clipId, name, by);
  const here = navButton("a keyframe at the playhead: set, or removed", `${param.label}: keyframe here`, () => setOrRemove(editor, target, param));
  here.append(html`<i class="keyframe-nav__diamond"></i>`);
  const reset = navButton("back to the preset", `${param.label}: back to the preset`, () => target.change((clip) => followingPreset(clip, name)));
  reset.append("↺");
  const [before, next] = [navButton("the keyframe before", `${param.label}: keyframe before`, go(-1)), navButton("the next keyframe", `${param.label}: next keyframe`, go(1))];
  before.append("‹");
  next.append("›");
  const sync = () => {
    const clip = editor.selected?.clip;
    if (!clip) return;
    here.classList.toggle("keyframe-nav__button--keyed", keyframesOf(clip, name).length > 0);
    here.classList.toggle("keyframe-nav__button--here", !!keyframeAt(clip, name, target.at));
    here.disabled = !target.isAtPlayhead;
    reset.disabled = !setsItself(clip, name);
  };
  return { element: html`<div class="keyframe-nav">${before}${here}${next}${reset}</div>`, sync };
}

function navButton(hint: string, label: string, act: () => void): HTMLButtonElement {
  return html<HTMLButtonElement>`<button class="keyframe-nav__button" title=${hint} aria-label=${label} onclick=${act}></button>`;
}

function setOrRemove(editor: Editor, target: ClipTarget, param: Param): void {
  const { timeline } = editor.session;
  const clip = editor.selected?.clip;
  if (!timeline || !clip || !target.isAtPlayhead) return;
  const { at } = target;
  const isThere = !!keyframeAt(clip, param.name, at);
  const value = valueOf(timeline, clip, param, at);
  target.change((now) => (isThere ? withoutKeyframe(now, param.name, at) : withKeyframe(now, param.name, at, value)));
  if (editor.view.now.showsLanes) editor.view.change({ keyframe: isThere ? null : { name: param.name, at } });
}

/** The playhead goes there, and the clip it is in is selected. */
function goToKeyframe(editor: Editor, clip: number, name: string, by: 1 | -1): void {
  const { timeline } = editor.session;
  const next = timeline && keyframeBeside(timeline, clip, name, { time: editor.playhead, by });
  if (!next) return;
  editor.view.select(next.clip);
  editor.seek(next.time);
}
