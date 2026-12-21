import type { FindShowReply, Reply, ShowSetup } from "../../generated/index.ts";
import { getJson, postJson } from "../../hosts/connection/connection.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SHOW } from "../../hosts/window/window.ts";
import { ShowSetupModel } from "./model/show-setup-model.ts";
import { ShowSetupView } from "./show-setup-view.ts";

/** In Setup, the screen "Show": the folders of scenes, the files, another show, a tablet. */
export const showSetup: Extension = {
  id: "show-setup",
  activate({ show, window, subscriptions }) {
    const model = new ShowSetupModel({
      load: () => getJson<ShowSetup>("/api/show"),
      editGroups: (edit) => postJson<Reply>("/api/show/groups", edit),
      find: (folder) => postJson<FindShowReply>("/api/show/find", folder),
      open: (folder) => postJson<Reply>("/api/show/open", folder),
    });
    const address = location.pathname + location.search;
    // (the other show loads the page anew: here again)
    const view = new ShowSetupView(model, show, () => history.replaceState(null, "", `${address}#${SHOW}`));
    if (location.hash === `#${SHOW}`) history.replaceState(null, "", address);
    const follow = () => {
      if (window.screen === SHOW) void model.load();
      else view.closeDialogs();
    };
    subscriptions.push(view, window.addTo("show", view.element, 20), window.addTo("show", view.tablet, 30), window.onDidChangeScreen(follow));
    follow();
  },
};
