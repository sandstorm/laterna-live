import { Disposable } from "../../core/disposable/disposable.ts";
import type { Show } from "../../core/show/show.ts";
import type { Actions } from "../actions/actions.ts";
import type { Controls } from "../controls/controls.ts";
import type { AppWindow } from "../window/window.ts";

/** One feature of the page. */
export interface Extension {
  readonly id: string;
  /** Puts it on the page: registers what it adds, and subscribes to the parts of the show that it draws. */
  activate(context: ExtensionContext): void;
}

/** What an extension works with. */
export interface ExtensionContext {
  /** The show, with a state already. */
  readonly show: Show;
  readonly window: AppWindow;
  readonly actions: Actions;
  readonly controls: Controls;
  /** What it registered: released when the page ends, the last one first. */
  readonly subscriptions: { dispose(): unknown }[];
}

/** Activates `extensions` in this order; one that fails is reported and leaves the others alone. Disposing the result ends all. */
export function activateAll(extensions: readonly Extension[], shared: Omit<ExtensionContext, "subscriptions">): Disposable {
  const subscriptions: { dispose(): unknown }[] = [];
  for (const extension of extensions) {
    try {
      extension.activate({ ...shared, subscriptions });
    } catch (error) {
      console.error(`the extension ${extension.id} did not start`, error);
      shared.window.showMessage(`${extension.id} did not start: ${error}`);
    }
  }
  return new Disposable(() => Disposable.from(...subscriptions).dispose());
}
