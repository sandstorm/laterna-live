import { selectedScene, selectScene } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import { keep, kept } from "../../hosts/device-storage/device-storage.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { controlMenu } from "./control-menu.ts";
import { StripView } from "./strip-view.ts";

/** What this device keeps the last selection under. */
const KEPT = "cn-sel";

/**
 * SEL: the selected scene on the desk, with its settings, presets and controls. Values are set wherever the scene runs, and
 * kept per scene.
 */
export const sceneStrip: Extension = {
  id: "scene-strip",
  activate({ show, window, actions, controls, subscriptions }) {
    selectLast(show);
    const view = new StripView(show, controls, (anchor, items) => {
      const flyout = window.openFlyout(anchor, controlMenu(items, () => window.closeFlyout()));
      flyout?.place();
    });
    const draw = () => {
      if (view.draw()) window.fitRows();
    };
    const drawAgain = () => {
      view.forget();
      draw();
    };
    subscriptions.push(
      window.addTo("desk", view.element, 10),
      show.onDidChange(["show", "controls", "live", "timelines"], draw),
      show.onDidChange(["show"], () => keepSelection(show)),
      controls.onDidRegister(drawAgain),
      actions.register("scene-strip.deselect", () => selectScene(show, null)),
      actions.registerKey({ key: "escape", action: "scene-strip.deselect", when: () => window.takesShowKeys && !!selectedScene(show.state) }),
    );
    draw();
  },
};

/** Where the show has no scene selected: the one selected on this device last time. */
function selectLast(show: Show): void {
  const last = kept(KEPT);
  if (last && !show.state.show.selected) selectScene(show, last);
  else keepSelection(show);
}

function keepSelection(show: Show): void {
  const { selected } = show.state.show;
  if (kept(KEPT) !== selected) keep(KEPT, selected);
}
