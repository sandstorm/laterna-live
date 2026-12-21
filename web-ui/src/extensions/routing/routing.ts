import type { Outputs, Reply, RoutingReply } from "../../generated/index.ts";
import { getJson, postJson } from "../../hosts/connection/connection.ts";
import { html } from "../../hosts/dom/dom.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SETUP, SHOW } from "../../hosts/window/window.ts";
import { CrucialChanges } from "./dialogs/crucial-changes.ts";
import { RoutingModel } from "./model/routing-model.ts";
import { RoutingScreen } from "./routing-screen.ts";
import { SetupBar } from "./setup-bar/setup-bar.ts";
import { ShowScreen } from "./show-screen/show-screen.ts";
import { TestImage } from "./test-image.ts";

const ROUTING = "routing";

/**
 * Two parts of Setup on one model. The screen "Routing": the MEs with their feeds and the multiview at the left, the surfaces in the
 * middle (one feed over several displays, each output a section of it, arranged in a dialog), the outputs at the right, wires between.
 * On the screen "Show" the frame rate of all. One bar under both: a change is live at once, or waits there for Apply.
 */
export const routing: Extension = {
  id: "routing",
  activate({ show, window, subscriptions }) {
    const model = new RoutingModel({
      load: () => getJson<Outputs>("/api/outputs"),
      send: (request) => postJson<RoutingReply>("/api/outputs", request),
      retry: () => postJson<Reply>("/api/retry", null),
    });
    const testImage = new TestImage(model, show);
    const dialogs = html`<div></div>`;
    const changes = new CrucialChanges(model, show, { host: dialogs, screen: () => window.screen });
    const bar = new SetupBar({ model, testImage, changes });
    const board = new RoutingScreen(model, show, { testImage, changes, dialogs });
    const whole = new ShowScreen(model);
    // (they ask the show only while someone looks at them)
    const follow = () => {
      changes.close();
      if (!window.needsSetup) testImage.stop();
      if (window.screen !== ROUTING) board.stop();
      if (window.screen !== SHOW) whole.stop();
      if (window.screen === ROUTING) board.start();
      if (window.screen === SHOW) whole.start();
    };
    subscriptions.push(
      board,
      whole,
      testImage,
      bar,
      window.addTo("setupbar", bar.element, 10),
      window.addTo("setupbar", dialogs, 20),
      window.registerScreen({ id: ROUTING, title: "Routing", group: SETUP, needsSetup: true, hint: "which output shows what; MEs, surfaces", order: 20, element: board.element }),
      window.addTo("show", whole.element, 10),
      window.onDidChangeScreen(follow),
    );
    follow();
  },
};
