// The settings of one scene (in the SEL strip): restart on take, frame rate, resolution; with the ⚙ its name and rows too.
import { html, classes } from "../common.ts";
import type { Arrangement, Scene } from "../generated/index.ts";
import { currentState, redraw } from "./link.ts";
import { arrangement, saveArrangement, restartOf } from "./arrangement.ts";
import { rowButtons } from "./banks.ts";
import { nameField } from "./widgets.ts";

/** the frame rates a scene can be capped to (0: every frame) */
const CAPS = [0, 30, 15, 10, 5, 2, 1];

/** the strip's ⚙ is open: the settings can be changed */
export let settingsOpen = false;

/** one setting's choices: [value, label] */
type Options<T> = [T, string][];

/** A field of the arrangement ("autoRestart", "cap", "scale") for scene `id`; undefined: back to the default. */
function setField<K extends "autoRestart" | "cap" | "scale">(field: K, id: string, value: Arrangement[K][string] | undefined): void {
  const now = arrangement();
  const values = { ...now[field] };
  if (value === undefined) delete values[id];
  else values[id] = value;
  saveArrangement({ ...now, [field]: values });
}

/** The scene's own name (empty, or the catalog's: none). */
function rename(scene: Scene, name: string): void {
  const now = arrangement();
  const names = { ...now.names };
  if (name && name !== scene.name) names[scene.id] = name;
  else delete names[scene.id];
  saveArrangement({ ...now, names });
}

/** One setting: as text (`edit` false: "title <b>choice</b>"), or a menu to choose. */
function choice<T>(edit: boolean, title: string, options: Options<T>, current: T, pick: (value: T) => void, hint?: string): HTMLElement {
  if (!edit) {
    const label = options.find(([v]) => v === current)?.[1] ?? `${current}`;
    return html`<span title=${hint ?? null}>${title}<b>${label}</b></span>`;
  }
  const chosen = options.findIndex(([v]) => v === current);
  /** another option chosen in the menu */
  const changed = (ev: Event) => pick(options[(ev.target as HTMLSelectElement).selectedIndex][0]);
  return html`<label title=${hint ?? null}>${title}<select onchange=${changed}>${options.map(([, label], k) => html`<option selected=${k === chosen}>${label}</option>`)}</select></label>`;
}

/** Restart on take, frame rate, resolution: one line of text with the ⚙; `edit`: menus to choose, with the name and
 *  the rows. Reads the arrangement. */
export function settings(scene: Scene, edit: boolean): HTMLElement {
  const now = arrangement();
  const restarts = restartOf(now, scene);
  const cap = now.cap[scene.id];
  const scale = now.scale[scene.id];
  /** the ⚙: the settings open or closed */
  const toggle = () => {
    settingsOpen = !settingsOpen;
    redraw();
  };
  const me = currentState().mes[currentState().activeMe];
  const restartHint = restarts ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview";
  const rates = CAPS.includes(cap?.fps ?? 0) ? CAPS : [...CAPS, cap.fps];
  const rateOptions: Options<number> = rates.map((fps) => [fps, fps ? `${fps}/s` : "every frame"]);
  const resolutions: Options<number> = [[1, "full"], [2, "half"], [4, "quarter"]];
  const setRestart = (restart: boolean) => setField("autoRestart", scene.id, restart);
  const setRate = (fps: number) => setField("cap", scene.id, fps ? { fps, blend: cap?.blend ?? true } : undefined);
  const setResolution = (div: number) => setField("scale", scene.id, div > 1 ? { div, dither: scale?.dither ?? false } : undefined);
  const ditherHint = "a fine noise, so soft gradients show no steps";
  return html`<div class=${edit ? "sets panel" : "sets"}>
    ${edit ? null : html`<button class=${classes("gearb", settingsOpen && "on")} title="change its name, the rows it is on, restart on take, frame rate, resolution" onclick=${toggle}>⚙</button>`}
    ${edit ? html`<label>name${nameField("pname", now.names[scene.id] ?? "", scene.name, (name) => rename(scene, name))}</label>` : null}
    ${edit ? html`<span>on ${me.name} as${rowButtons(me, scene)}</span>` : null}
    ${choice(edit, "on take", [[true, "restart"], [false, "keep running"]], restarts, setRestart, restartHint)}
    ${choice(edit, "frame rate", rateOptions, cap?.fps ?? 0, setRate)}
    ${cap ? choice(edit, "between renders", [[true, "crossfade"], [false, "hold"]], cap.blend, (blend) => setField("cap", scene.id, { ...cap, blend })) : null}
    ${choice(edit, "resolution", resolutions, scale?.div ?? 1, setResolution, "a change reloads the patch")}
    ${scale ? choice(edit, "dither", [[false, "off"], [true, "noise"]], scale.dither, (dither) => setField("scale", scene.id, { ...scale, dither }), ditherHint) : null}
  </div>`;
}
