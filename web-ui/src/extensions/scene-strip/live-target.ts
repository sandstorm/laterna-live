import type { Param, Scene } from "../../generated/index.ts";
import { controlsOf, isOnAir, sceneById, sendToScene, setValue, valueNow } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import type { ColorHarmony, ControlTarget } from "../../hosts/controls/controls.ts";

/** The scene `id` as it runs, wherever that is: its values are set at once, and the beat or the sound may move them. */
export function liveTarget(show: Show, first: Scene): ControlTarget {
  const { id } = first;
  return {
    get scene() {
      return sceneById(show.state, id) ?? first;
    },
    size: show.activeMe.size,
    valueOf: (param) => valueNow(show.state, id, param),
    set: (param, value) => setValue(show, id, param.name, value),
    isMoved: (param) => !!controlsOf(show.state, id).animations?.[param.name],
    movedNote: "Follows the beat or the sound: its colours are set with the button over its fader.",
    isShown: () => show.state.show.selected === id,
    // (half-typed names never go out)
    waitsForEnter: () => isOnAir(show.state, id),
    hue: {
      of: (param) => show.state.live.scenes[id]?.hues?.[param.name],
      turn: (param, position) => turnHue(show, { id, param, position }),
    },
    harmony: harmonyOf(show, id),
  };
}

/** (the same key as the value's own: the last of the two counts) */
function turnHue(show: Show, { id, param, position }: { id: string; param: Param; position: number }): void {
  show.sendSoon(`${id}\n${param.name}`, { scene: id, do: "hue", name: param.name, pos: position });
}

function harmonyOf(show: Show, id: string): ColorHarmony {
  return {
    now: () => controlsOf(show.state, id).harmony ?? null,
    choose: (harmony) => sendToScene(show, id, { do: "setHarmony", harmony }),
    note() {
      const me = show.activeMe;
      const isKey = sceneById(show.state, id)?.look.role === "key";
      return me.keepsColors === "on" && !isKey ? `kept on ${me.name}` : "";
    },
  };
}
