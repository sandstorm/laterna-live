import type { SoundOutputs } from "../../generated/index.ts";
import type { Shared } from "../../core/show/show.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SHOW } from "../../hosts/window/window.ts";
import { SoundOutputsView } from "./sound-outputs-view.ts";

/** In Setup, on the screen "Show": the outputs the timelines' songs are heard on, each a channel of a sound device with a name. */
export const soundOutputs: Extension = {
  id: "sound-outputs",
  activate({ show, window, actions, subscriptions }) {
    const view = new SoundOutputsView({
      change: (settings) => show.change(SETTINGS, settings, { do: "setSoundOutputs", outputs: settings }),
      test: (output) => show.send({ do: "testSound", output }),
      findDevices: () => show.send({ do: "findSoundDevices" }),
      // (the extension that measures it, if it is there)
      measureDelay: () => actions.has(MEASURE) && actions.run(MEASURE),
    });
    const draw = () => {
      if (window.screen === SHOW) view.draw(show.state.sound);
    };
    // (devices are plugged in and out: looked at whenever the screen opens)
    const open = () => {
      if (window.screen === SHOW) show.send({ do: "findSoundDevices" });
      draw();
    };
    subscriptions.push(window.addTo("show", view.element, 15), show.onDidChange(["sound"], draw), window.onDidChangeScreen(open));
    draw();
  },
};

const MEASURE = "delay-measure.open";

const SETTINGS: Shared<SoundOutputs> = {
  key: "soundOutputs",
  of: (state) => state.sound.settings,
  with: (state, settings) => ({ ...state, sound: { ...state.sound, settings } }),
};
