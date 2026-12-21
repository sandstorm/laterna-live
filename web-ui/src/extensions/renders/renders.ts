import type { Reply, RenderRequest } from "../../generated/index.ts";
import { saveLook } from "../../core/scenes/scenes.ts";
import { postJson } from "../../hosts/connection/connection.ts";
import type { Extension } from "../../hosts/extension-host/extension-host.ts";
import { SHOW } from "../../hosts/window/window.ts";
import { RendersView } from "./renders-view.ts";

/** In Setup, on the screen "Show": every scene's thumbnail anew, the audio gains measured with a song and applied. */
export const renders: Extension = {
  id: "renders",
  activate({ show, window, subscriptions }) {
    const view = new RendersView({
      start: async (request: RenderRequest) => {
        const reply = await postJson<Reply>("/api/renders", request).catch((): Reply => ({ ok: false, error: "the switcher is not reachable" }));
        return reply.error ?? null;
      },
      stop: () => void postJson<Reply>("/api/renders/stop", null).catch(() => null),
      apply: (changes) => changes.forEach(({ scene, look }) => saveLook(show, scene, look)),
    });
    const draw = () => {
      view.drawBar(show.state.live.renderJob ?? null);
      if (window.screen === SHOW) view.draw(show.state);
    };
    // (the live part comes many times a second: drawn again only when the render said something new)
    let said = "";
    const follow = () => {
      const now = JSON.stringify(show.state.live.renderJob ?? null);
      if (now !== said) draw();
      said = now;
    };
    subscriptions.push(
      window.addTo("show", view.element, 25),
      window.addTo("setupbar", view.bar, 30),
      show.onDidChange(["live"], follow),
      show.onDidChange(["music", "show"], draw),
      window.onDidChangeScreen(draw),
    );
    draw();
  },
};
