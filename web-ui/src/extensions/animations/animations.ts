import type { Animation, Param, Scene } from "../../generated/index.ts";
import { hasFader, INTENSITY } from "../../core/params/params.ts";
import { controlsOf } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import type { Addition } from "../../hosts/controls/controls.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import type { Extension, ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import type { AppWindow } from "../../hosts/window/window.ts";
import { AnimationEditor } from "./animation-editor.ts";
import { animationText } from "./model/animation.ts";

/**
 * The ♩ button of a live number or colour: it is fixed, or follows the beat or the sound. (The intensity, how strongly those
 * move the others, follows nothing.)
 */
export const animations: Extension = {
  id: "animations",
  activate({ show, window, controls, subscriptions }) {
    subscriptions.push(
      controls.registerControlExtra((scene, param) => {
        if (param.name === INTENSITY) return { element: html`<span class="animation-button__intensity">intensity</span>`, sync: () => {} };
        return param.kind === "float" || param.kind === "color" ? animationButton({ show, window }, scene, param) : null;
      }),
    );
  },
};

type Page = Pick<ExtensionContext, "show" | "window">;

function animationButton({ show, window }: Page, scene: Scene, param: Param): Addition {
  const isWide = hasFader(param);
  const still = isWide ? "♩ beat" : "♩";
  const button: HTMLElement = html`<button class=${classes("animation-button opens", isWide && "animation-button--wide")} title="fixed, or follow the beat or the sound"
    onclick=${() => openEditor({ show, window }, { scene, param, button })}>${still}</button>`;
  const sync = () => {
    const animation = animationOf(show, scene, param);
    const text = animation ? animationText(animation) : still;
    if (button.textContent !== text) button.textContent = text;
    button.classList.toggle("animation-button--on", !!animation);
  };
  return { element: button, sync };
}

function openEditor({ show, window }: Page, { scene, param, button }: { scene: Scene; param: Param; button: HTMLElement }): void {
  const editor: AnimationEditor = new AnimationEditor({
    param,
    animation: animationOf(show, scene, param),
    value: controlsOf(show.state, scene.id).values?.[param.name] ?? param.default,
    // (at most once a frame: an end is dragged)
    onChange: (animation) => show.sendSoon(`${scene.id}\n${param.name}\nanimation`, { scene: scene.id, do: "setAnimation", name: param.name, animation }),
    onDraw: () => flyout?.place(),
  });
  const flyout = window.openFlyout(button, editor.element);
  if (flyout) closeWithScene(show, scene.id, flyout);
}

/** The flyout closes when another scene's controls are shown. */
function closeWithScene(show: Show, scene: string, flyout: NonNullable<ReturnType<AppWindow["openFlyout"]>>): void {
  const following = show.onDidChange(["show"], () => {
    if (show.state.show.selected !== scene) flyout.close();
  });
  flyout.onDidClose(() => following.dispose());
}

function animationOf(show: Show, scene: Scene, param: Param): Animation | null {
  return controlsOf(show.state, scene.id).animations?.[param.name] ?? null;
}
