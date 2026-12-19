// The settings of one scene (in the SEL strip): restart on take, frame rate, resolution; with the ⚙ its name and rows too.
import { html, classes } from "../common.ts";
import type { Layout, Scene } from "../generated/index.ts";
import { currentState, redraw } from "./link.ts";
import { layout, saveLayout, restartOf } from "./layout.ts";
import { rowButtons } from "./banks.ts";
import { nameField } from "./widgets.ts";

/** the frame rates a scene can be capped to (0: every frame) */
const CAPS = [0, 30, 15, 10, 5, 2, 1];

/** the strip's ⚙ is open: the settings can be changed */
export let settingsOpen = false;

/** one setting's choices: [value, label] */
type Options<T> = [T, string][];

/** A field of the layout ("restart", "cap", "scale") for scene `id`; undefined: back to the default. */
function setField<K extends "restart" | "cap" | "scale">(field: K, id: string, value: Layout[K][string] | undefined): void {
  const now = layout();
  const values = { ...now[field] };
  if (value === undefined) delete values[id];
  else values[id] = value;
  saveLayout({ ...now, [field]: values });
}

/** The scene's own name (empty, or the catalog's: none). */
function rename(e: Scene, name: string): void {
  const now = layout();
  const names = { ...now.names };
  if (name && name !== e.name) names[e.id] = name;
  else delete names[e.id];
  saveLayout({ ...now, names });
}

/** One setting: as text (`edit` false: "title <b>choice</b>"), or a menu to choose. */
function choice<T>(edit: boolean, title: string, options: Options<T>, current: T, pick: (value: T) => void, hint?: string): HTMLElement {
  if (!edit) {
    const label = options.find(([v]) => v === current)?.[1] ?? `${current}`;
    return html`<span title=${hint ?? null}>${title}<b>${label}</b></span>`;
  }
  const chosen = options.findIndex(([v]) => v === current);
  const menu = html<HTMLSelectElement>`<select>${options.map(([, label], k) => html`<option selected=${k === chosen}>${label}</option>`)}</select>`;
  menu.onchange = () => pick(options[menu.selectedIndex][0]);
  return html`<label title=${hint ?? null}>${title}${menu}</label>`;
}

/** Restart on take, frame rate, resolution: one line of text with the ⚙; `edit`: menus to choose, with the name and
 *  the rows. Reads the layout. */
export function settings(e: Scene, edit: boolean): HTMLElement {
  const l = layout();
  const restarts = restartOf(l, e);
  const cap = l.cap[e.id];
  const scale = l.scale[e.id];
  const items: HTMLElement[] = [];
  if (!edit) {
    const toggle = () => {
      settingsOpen = !settingsOpen;
      redraw();
    };
    items.push(html`<button class=${classes("gearb", settingsOpen && "on")} title="change its name, the rows it is on, restart on take, frame rate, resolution" onclick=${toggle}>⚙</button>`);
  }
  if (edit) {
    const me = currentState().mes[currentState().active];
    items.push(html`<label>name${nameField("pname", l.names[e.id] ?? "", e.name, (name) => rename(e, name))}</label>`);
    items.push(html`<span>on ${me.name} as${rowButtons(me, e)}</span>`);
  }
  const restartHint = restarts ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview";
  items.push(choice(edit, "on take", [[true, "restart"], [false, "keep running"]], restarts, (v) => setField("restart", e.id, v), restartHint));

  const rates = CAPS.includes(cap?.fps ?? 0) ? CAPS : [...CAPS, cap.fps];
  const rateOptions: Options<number> = rates.map((f) => [f, f ? `${f}/s` : "every frame"]);
  items.push(choice(edit, "frame rate", rateOptions, cap?.fps ?? 0, (fps) => setField("cap", e.id, fps ? { fps, blend: cap?.blend ?? true } : undefined)));
  if (cap) items.push(choice(edit, "between renders", [[true, "crossfade"], [false, "hold"]], cap.blend, (blend) => setField("cap", e.id, { ...cap, blend })));

  const resolutions: Options<number> = [[1, "full"], [2, "half"], [4, "quarter"]];
  const setResolution = (div: number) => setField("scale", e.id, div > 1 ? { div, dither: scale?.dither ?? false } : undefined);
  items.push(choice(edit, "resolution", resolutions, scale?.div ?? 1, setResolution, "a change reloads the patch"));
  if (scale) {
    const hint = "a fine noise, so soft gradients show no steps";
    items.push(choice(edit, "dither", [[false, "off"], [true, "noise"]], scale.dither, (dither) => setField("scale", e.id, { ...scale, dither }), hint));
  }
  return html`<div class=${edit ? "sets panel" : "sets"}>${items}</div>`;
}
