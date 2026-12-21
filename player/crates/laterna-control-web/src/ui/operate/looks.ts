// The scenes' looks (laterna_core::show::state::SceneLook): role, name, restart on take, frame rate cap, render scale.
// A change is shown at once and sent; the show's look counts again once it has the change (or did not take it).
import type { Scene, SceneLook } from "../generated/index.ts";
import { currentState } from "./link.ts";
import { change, shown, type Shared } from "./changes.ts";

/** the look of the scene `id` in the show */
const lookIn = (id: string): Shared<SceneLook | undefined> => ({ key: "look " + id, of: (state) => state.scenes.find((scene) => scene.id === id)?.look });

/** The look of `scene` shown: ours on its way, else the show's. */
export function lookOf(scene: Scene): SceneLook {
  return shown(lookIn(scene.id), scene.look)!;
}

/** The look of the scene `id` (a scene the show does not have: a background with nothing set). */
export function lookById(id: string): SceneLook {
  const scene = currentState().scenes.find((x) => x.id === id);
  return scene ? lookOf(scene) : { role: "background" };
}

/** `scene` looks like `look` from now on: shown at once, sent to the show. */
export function saveLook(scene: Scene, look: SceneLook): void {
  change(lookIn(scene.id), look, { do: "setLook", scene: scene.id, look });
}
