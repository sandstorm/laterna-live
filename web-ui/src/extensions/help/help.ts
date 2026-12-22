import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SETUP } from "../../hosts/window/window.ts";
import { html } from "../../hosts/dom/dom.ts";
import { wheelDegrees } from "../../core/speed-editor/speed-editor.ts";
import { helpView, type HelpDevice } from "./help-view.ts";
import { tested, testText, type WheelTest } from "./model/wheel-test.ts";
import { turnWheel } from "./speed-editor-drawing.ts";
import "./help.css";

const SCREEN = "controllers";

/** Setup → Controllers: a drawing of each controller and what its parts do. The Speed Editor's drawn wheel turns with the real
 *  one, and a key held measures the wheel (`WheelTest`). The actions `help.apc` and `help.speedEditor` turn to it. */
export const help: Extension = {
  id: "help",
  activate({ show, window, actions, subscriptions }) {
    const wheel = html`<p class="help-page__wheel-test" title="Wheel test"></p>`;
    const view = helpView(wheel);
    let test: WheelTest | null = null;
    const turn = () => turnWheel(view.element, wheelDegrees(show.state.live.speedEditor.input));
    const measure = () => {
      test = tested(test, show.state.live.speedEditor.input, performance.now());
      wheel.textContent = `Wheel: ${testText(test)}`;
      turn();
    };
    measure();
    // a tab or SOURCE / TIMELINE draws the device anew: its wheel where the real one is
    view.element.addEventListener("click", turn);
    const open = (device: HelpDevice) => {
      view.show(device);
      window.showScreen(SCREEN);
      turn();
    };
    subscriptions.push(
      window.registerScreen({ id: SCREEN, title: "Controllers", group: SETUP, hint: "APC and Speed Editor help", order: 40, element: view.element }),
      actions.register("help.apc", () => open("apc")),
      actions.register("help.speedEditor", () => open("speed-editor")),
      show.onDidChange(["live"], measure),
    );
  },
};
