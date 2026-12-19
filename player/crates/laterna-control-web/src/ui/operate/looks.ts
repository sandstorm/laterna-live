// The scenes' looks (laterna_core::show::state::SceneLook): role, name, restart on take, frame rate cap, render scale.
// A change is shown at once and sent; the show's look counts again once it has the change (or did not take it).
import { sortedJson } from "../common.ts";
import type { Scene, SceneLook, UiState } from "../generated/index.ts";
import { currentState, message, redraw } from "./link.ts";
import { rebuild } from "./view.ts";

/** looks changed here that the show has not confirmed yet, by scene: shown meanwhile */
const pending = new Map<string, { look: SceneLook; since: number }>();

/** The look of `scene` shown: ours on its way, else the show's. */
export function lookOf(scene: Scene): SceneLook {
  return pending.get(scene.id)?.look ?? scene.look;
}

/** The look of the scene `id` (a scene the show does not have: a background with nothing set). */
export function lookById(id: string): SceneLook {
  const scene = currentState().scenes.find((x) => x.id === id);
  return scene ? lookOf(scene) : { role: "background" };
}

/** `scene` looks like `look` from now on: shown at once, sent to the show. */
export function saveLook(scene: Scene, look: SceneLook): void {
  pending.set(scene.id, { look, since: Date.now() });
  rebuild();
  redraw();
  message({ look: { scene: scene.id, look } });
}

/** A look the show has, or one it did not take after a while, is no longer ours. */
export function settleLooks(state: UiState): void {
  for (const [id, { look, since }] of pending) {
    const shown = state.scenes.find((scene) => scene.id === id)?.look;
    if (sortedJson(shown) === sortedJson(look) || Date.now() - since > 3000) pending.delete(id);
  }
}
