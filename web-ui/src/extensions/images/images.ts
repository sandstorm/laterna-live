import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { imageControl } from "./image-control.ts";

/** The control of an image: the scene's and the show's images, and an upload. */
export const images: Extension = {
  id: "images",
  activate({ window, controls, subscriptions }) {
    const onError = (message: string) => window.showMessage(message);
    subscriptions.push(controls.registerKind("image", (param, target, extras) => imageControl(param, target, { extras, onError })));
  },
};
