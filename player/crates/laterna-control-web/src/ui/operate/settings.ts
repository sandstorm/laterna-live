// The settings of one scene (in the SEL strip): restart on take, automix, frame rate, resolution; with the ⚙ its name and rows too.
import { html, classes } from "../common.ts";
import type { Scene, SceneLook } from "../generated/index.ts";
import { currentState, redraw } from "./link.ts";
import { restartOf } from "./arrangement.ts";
import { lookOf, saveLook } from "./looks.ts";
import { rowButtons } from "./banks.ts";
import { ui } from "./ui.ts";
import { nameField } from "./widgets.ts";

/** the frame rates a scene can be capped to (0: every frame) */
const CAPS = [0, 30, 15, 10, 5, 2, 1];

/** one setting's choices: [value, label] */
type Options<T> = [T, string][];

/** A field of the look of `scene` ("autoRestart", "automix", "frameRateCap", "renderScale", "name"); undefined: back to the default. */
function setField<K extends "autoRestart" | "automix" | "frameRateCap" | "renderScale" | "name">(scene: Scene, field: K, value: SceneLook[K] | undefined): void {
  const look = { ...lookOf(scene) };
  if (value === undefined) delete look[field];
  else look[field] = value;
  saveLook(scene, look);
}

/** The scene's own name (empty, or the catalog's: none). */
function rename(scene: Scene, name: string): void {
  setField(scene, "name", name && name !== scene.name ? name : undefined);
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

/** Restart on take, automix, frame rate, resolution: one line of text with the ⚙; `edit`: menus to choose, with the name and
 *  the rows. Reads the arrangement. */
export function settings(scene: Scene, edit: boolean): HTMLElement {
  const look = lookOf(scene);
  const restarts = restartOf(scene);
  const cap = look.frameRateCap;
  const scale = look.renderScale;
  /** the ⚙: the settings open or closed */
  const toggle = () => {
    ui.settingsOpen = !ui.settingsOpen;
    redraw();
  };
  const me = currentState().mes[currentState().activeMe];
  const restartHint = restarts ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview";
  const rates = CAPS.includes(cap?.fps ?? 0) ? CAPS : [...CAPS, cap!.fps];
  const rateOptions: Options<number> = rates.map((fps) => [fps, fps ? `${fps}/s` : "every frame"]);
  const resolutions: Options<number> = [[1, "full"], [2, "half"], [4, "quarter"]];
  const setRestart = (restart: boolean) => setField(scene, "autoRestart", restart);
  const setAutomix = (picks: boolean) => setField(scene, "automix", picks ? undefined : false);
  const setRate = (fps: number) => setField(scene, "frameRateCap", fps ? { fps, blend: cap?.blend ?? true } : undefined);
  const setResolution = (div: number) => setField(scene, "renderScale", div > 1 ? { div, dither: scale?.dither ?? false } : undefined);
  const ditherHint = "a fine noise, so soft gradients show no steps";
  return html`<div class=${edit ? "sets panel" : "sets"}>
    ${edit ? null : html`<button class=${classes("gearb", ui.settingsOpen && "on")} title="change its name, the rows it is on, restart on take, automix, frame rate, resolution" onclick=${toggle}>⚙</button>`}
    ${edit ? html`<label>name${nameField("pname", look.name ?? "", scene.name, (name) => rename(scene, name))}</label>` : null}
    ${edit ? html`<span>on ${me.name} as${rowButtons(me, scene)}</span>` : null}
    ${choice(edit, "on take", [[true, "restart"], [false, "keep running"]], restarts, setRestart, restartHint)}
    ${look.role === "key" ? null : choice(edit, "automix", [[true, "may pick it"], [false, "leaves it out"]], look.automix ?? true, setAutomix, "whether automix may put it on air by itself")}
    ${choice(edit, "frame rate", rateOptions, cap?.fps ?? 0, setRate)}
    ${cap ? choice(edit, "between renders", [[true, "crossfade"], [false, "hold"]], cap.blend, (blend) => setField(scene, "frameRateCap", { ...cap, blend })) : null}
    ${choice(edit, "resolution", resolutions, scale?.div ?? 1, setResolution, "a change reloads the patch")}
    ${scale ? choice(edit, "dither", [[false, "off"], [true, "noise"]], scale.dither, (dither) => setField(scene, "renderScale", { ...scale, dither }), ditherHint) : null}
  </div>`;
}
