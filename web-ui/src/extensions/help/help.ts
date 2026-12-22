import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SETUP } from "../../hosts/window/window.ts";
import { helpView, type HelpDevice } from "./help-view.ts";
import "./help.css";

const SCREEN = "controllers";

/** Setup → Controllers: a drawing of each controller and what its parts do. The actions `help.apc` and `help.speedEditor` turn to it. */
export const help: Extension = {
  id: "help",
  activate({ window, actions, subscriptions }) {
    const view = helpView();
    const open = (device: HelpDevice) => {
      view.show(device);
      window.showScreen(SCREEN);
    };
    subscriptions.push(
      window.registerScreen({ id: SCREEN, title: "Controllers", group: SETUP, hint: "APC and Speed Editor help", order: 40, element: view.element }),
      actions.register("help.apc", () => open("apc")),
      actions.register("help.speedEditor", () => open("speed-editor")),
    );
  },
};
