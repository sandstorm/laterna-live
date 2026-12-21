import type { Param, Scene } from "../../generated/index.ts";
import { isRanged } from "../../core/params/params.ts";
import { controlsOf, sendToScene } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import type { Addition } from "../../hosts/controls/controls.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import "./pinning.css";

/**
 * A value pinned stays as it is when the scene is randomized (🎲, also on the APC): a background colour that must stay. Set in
 * the menu of the control's name; a pinned one shows a pin there.
 */
export const pinning: Extension = {
  id: "pinning",
  activate({ show, controls, subscriptions }) {
    subscriptions.push(
      controls.registerControlMenu((scene, param) => {
        if (!isRandomized(param)) return null;
        const isOn = isPinned(show, scene, param);
        return { label: "Pin", isOn, act: () => sendToScene(show, scene.id, { do: "pin", name: param.name, pinned: !isOn }) };
      }),
      controls.registerControlExtra((scene, param) => (isRandomized(param) ? pinMark(show, scene, param) : null)),
    );
  },
};

/** What the dice change: numbers and points with a range, colours (as the show's `randomize` does). */
export function isRandomized(param: Param): boolean {
  return isRanged(param) || param.kind === "color" || (param.kind === "point" && param.min !== null && param.max !== null);
}

function isPinned(show: Show, scene: Scene, param: Param): boolean {
  return controlsOf(show.state, scene.id).pinned?.includes(param.name) ?? false;
}

function pinMark(show: Show, scene: Scene, param: Param): Addition {
  const element = html`<span class="pin-mark" title="Pinned" hidden>📌</span>`;
  return { element, sync: () => void (element.hidden = !isPinned(show, scene, param)) };
}
