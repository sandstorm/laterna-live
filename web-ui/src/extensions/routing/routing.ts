import type { Outputs, Reply, RoutingReply } from "../../generated/index.ts";
import { getJson, postJson } from "../../hosts/connection/connection.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SETUP, SHOW } from "../../hosts/window/window.ts";
import { RoutingModel } from "./model/routing-model.ts";
import { RoutingScreen } from "./routing-screen.ts";
import { ShowScreen } from "./show-screen/show-screen.ts";
import { SurfacesScreen } from "./surfaces-screen/surfaces-screen.ts";

const ROUTING = "routing";
const SURFACES = "surfaces";

/**
 * Three parts of Setup on one model. The screen "Routing": the MEs with their feeds and the multiview at the left, the outputs at the
 * right, wires between. On the screen "Show" the frame rate of all. A change is live at once; in setup mode only.
 */
export const routing: Extension = {
  id: "routing",
  activate({ show, window, subscriptions }) {
    const model = new RoutingModel({
      load: () => getJson<Outputs>("/api/outputs"),
      send: (request) => postJson<RoutingReply>("/api/outputs", request),
      retry: () => postJson<Reply>("/api/retry", null),
    });
    const board = new RoutingScreen(model, show);
    const surfaces = new SurfacesScreen(model, show);
    const whole = new ShowScreen(model, show);
    // (they ask the show only while someone looks at them)
    const follow = () => {
      for (const [id, screen] of [[ROUTING, board], [SURFACES, surfaces], [SHOW, whole]] as const) if (window.screen !== id) screen.stop();
      if (window.screen === ROUTING) board.start();
      if (window.screen === SURFACES) surfaces.start();
      if (window.screen === SHOW) whole.start();
    };
    subscriptions.push(
      board,
      surfaces,
      whole,
      window.registerScreen({ id: ROUTING, title: "Routing", group: SETUP, needsSetup: true, hint: "which output shows what; the MEs", order: 20, element: board.element }),
      window.registerScreen({ id: SURFACES, title: "Surfaces", group: SETUP, needsSetup: true, hint: "one picture over several displays", order: 25, element: surfaces.element }),
      window.addTo("show", whole.element, 10),
      window.onDidChangeScreen(follow),
    );
    follow();
  },
};
