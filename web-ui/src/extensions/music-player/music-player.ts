import type { MusicCommand } from "../../generated/index.ts";
import { Disposable } from "../../core/disposable/disposable.ts";
import { Peaks } from "../../core/peaks/peaks.ts";
import { nameOf } from "../../core/scenes/scenes.ts";
import type { Extension, ExtensionContext } from "../../hosts/extension-host/extension-host.ts";
import { folderServer } from "../../hosts/linked-folders/linked-folders.ts";
import { fetchPeaks, onSoundFilesDropped } from "../../hosts/sound-files/sound-files.ts";
import { AddSongs } from "./add-songs.ts";
import { isRunning, MusicClock } from "./model/music-clock.ts";
import { MusicButton } from "./music-button.ts";
import { MusicPanel } from "./music-panel.ts";

/** How often the time is drawn (ms). */
const TICK_MS = 200;

/** The show's music, independent of what the MEs show: in the top bar what plays, and in its flyout the player with its playlist. */
export const musicPlayer: Extension = {
  id: "music-player",
  activate(context) {
    const { show, window, subscriptions } = context;
    const clock = new MusicClock();
    const peaks = new Peaks(fetchPeaks);
    const send = playing(context);
    const say = (message: string) => window.showMessage(message);
    const adding = new AddSongs({ show, server: folderServer, say });
    const panel = new MusicPanel({ show, send, adding, peaks });
    const button = new MusicButton(send, () => {
      const flyout = window.openFlyout(button.opener, panel.element);
      if (!flyout) return;
      draw();
      flyout.place();
      void adding.readFolder();
    });
    const tick = () => {
      const { music } = show.state;
      const position = clock.position(performance.now());
      button.showPosition(music, position);
      if (panel.element.isConnected) panel.showPosition(music, position);
    };
    const draw = () => {
      const { music } = show.state;
      clock.tell(music, performance.now());
      button.draw(music);
      if (panel.element.isConnected) panel.draw();
      tick();
    };
    onSoundFilesDropped(button.element, { light: (on) => button.element.classList.toggle("music-button--takes-files", on), take: (files) => void adding.upload(files), say });
    const ticking = setInterval(() => isRunning(show.state.music) && tick(), TICK_MS);
    subscriptions.push(
      window.addTo("topbar", button.element, 15),
      show.onDidChange(["music", "sound", "show"], draw),
      peaks.onDidChange(draw),
      new Disposable(() => clearInterval(ticking)),
    );
    draw();
  },
};

/** Sends what the player shall do; Play while a timeline on air plays its songs is not sent: it says which one does. */
function playing({ show, window }: ExtensionContext): (command: MusicCommand) => void {
  return (command) => {
    const { heldBy } = show.state.music;
    if (command.do === "playMusic" && heldBy) window.showMessage(`${nameOf(show.state, heldBy)} is on air with its songs`);
    else show.send(command);
  };
}
