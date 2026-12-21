import type { Param } from "../../generated/index.ts";
import type { ParamOf } from "../../core/params/params.ts";
import { Disposable } from "../../core/disposable/disposable.ts";
import type { Part } from "../../core/show/show.ts";
import type { ControlTarget } from "../../hosts/controls/controls.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension, ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { ColorPicker } from "./color-picker.ts";
import { isColor } from "./model/color-wheel.ts";

/** The parts of the show that a target's colours come from. */
const PARTS: readonly Part[] = ["show", "controls", "live", "timelines"];

/** The colour picker, for the colours of a scene that runs and of a clip in a timeline. */
export const colors: Extension = {
  id: "colors",
  activate({ show, window, controls, subscriptions }) {
    subscriptions.push(
      controls.registerColorPicker((param, target, anchor) => {
        if (isColor(param)) open({ show, window }, { param, target, anchor });
      }),
    );
  },
};

/** What is picked, and the button it is picked at. */
interface Picked {
  readonly param: ParamOf<"color">;
  readonly target: ControlTarget;
  readonly anchor: HTMLElement;
}

function open({ show, window }: Pick<ExtensionContext, "show" | "window">, { param, target, anchor }: Picked): void {
  const place = html`<div></div>`;
  let picker: ColorPicker | null = null;
  const pick = (next: ParamOf<"color">) => {
    picker?.dispose();
    picker = new ColorPicker(next, target, pick);
    place.replaceChildren(picker.element);
  };
  pick(param);
  const flyout = window.openFlyout(anchor, place);
  if (!flyout) return;
  const follow = () => {
    if (target.isShown?.() === false || !hasColor(target, param)) flyout.close();
    else picker?.sync();
  };
  const following = Disposable.from(show.onDidChange(PARTS, follow), target.onDidChange?.(follow) ?? new Disposable(() => {}));
  flyout.onDidClose(() => {
    following.dispose();
    picker?.dispose();
  });
}

function hasColor(target: ControlTarget, { name }: Param): boolean {
  return target.scene.params.some((param) => param.name === name);
}
