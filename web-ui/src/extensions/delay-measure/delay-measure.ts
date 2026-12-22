import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { DelayDialog } from "./delay-dialog.ts";

/** The sound's delay measured with a camera and a microphone on the Laterna Mac: `delay-measure.open` (Setup → Show → Sound). */
export const delayMeasure: Extension = {
  id: "delay-measure",
  activate({ show, actions, subscriptions }) {
    subscriptions.push(actions.register("delay-measure.open", () => new DelayDialog(show).open(document.body)));
  },
};
