import type { Outputs, Reply, RoutingReply } from "../../generated/index.ts";
import { getJson, postJson } from "../../hosts/connection/connection.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { RoutingModel } from "./model/routing-model.ts";
import { RoutingScreen } from "./routing-screen.ts";

const SCREEN = "routing";

/**
 * The screen Routing: the MEs with their feeds and the multiview at the left, the outputs at the right, wires between. A
 * change is live at once.
 */
export const routing: Extension = {
  id: "routing",
  activate({ show, window, subscriptions }) {
    const model = new RoutingModel({
      load: () => getJson<Outputs>("/api/outputs"),
      send: (request) => postJson<RoutingReply>("/api/outputs", request),
      retry: () => postJson<Reply>("/api/retry", null),
    });
    const screen = new RoutingScreen(model, show);
    // (it asks the show only while someone looks at it)
    const follow = () => (window.screen === SCREEN ? screen.start() : screen.stop());
    subscriptions.push(
      screen,
      window.registerScreen({ id: SCREEN, title: "Routing", hint: "which output shows what; the MEs", order: 30, element: screen.element }),
      window.onDidChangeScreen(follow),
    );
    follow();
  },
};
