import { keep, kept } from "../../hosts/device-storage/device-storage.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";

/** What this device last said of a start. */
const KEPT = "cn-start-note";

/** What a start of the show says ("Restarted after a crash at 21:14.", a change taken back): once, as a message. */
export const startNote: Extension = {
  id: "start-note",
  activate({ show, window, subscriptions }) {
    const say = () => {
      const note = show.state.show.startNote;
      if (note === null || kept(KEPT) === note) return;
      keep(KEPT, note);
      window.showMessage(note);
    };
    subscriptions.push(show.onDidChange(["show"], say));
    say();
  },
};
