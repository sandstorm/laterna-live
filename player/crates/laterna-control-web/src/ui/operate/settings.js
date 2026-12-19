// The settings of one patch (in the SEL strip): restart on take, frame rate, resolution; with the ⚙ its name and rows too.
import { el } from "../common.js";
import { state, redraw } from "./link.js";
import { layout, saveLayout, restartOf } from "./layout.js";
import { rowButtons } from "./layers.js";
import { nameField } from "./widgets.js";

const CAPS = [0, 30, 15, 10, 5, 2, 1];

// the strip's ⚙: its settings can be changed
export let setsOpen = false;

/** restart on take, frame rate, resolution: one line of text with the ⚙; `edit`: to choose, with the name and the rows */
export function settings(e, edit) {
  const l = layout();
  const rs = restartOf(l, e), cap = l.cap[e.id], sc = l.scale[e.id];
  const box = el("div", edit ? "sets panel" : "sets");
  const gear = el("button", "gearb" + (setsOpen ? " on" : ""), "⚙");
  gear.title = "change its name, the rows it is on, restart on take, frame rate, resolution";
  gear.onclick = () => { setsOpen = !setsOpen; redraw(); };
  if (!edit) box.append(gear);
  // one field of the layout ("restart", "cap", "scale") for this patch; undefined: the default
  const set = (field, v) => {
    const now = layout(), m = { ...now[field] };
    if (v === undefined) delete m[e.id]; else m[e.id] = v;
    saveLayout({ ...now, [field]: m });
  };
  const choice = (title, options, cur, pick, hint) => {
    const item = el(edit ? "label" : "span", "", title);
    if (hint) item.title = hint;
    if (edit) {
      const s = el("select");
      for (const [, label] of options) s.append(el("option", "", label));
      s.selectedIndex = options.findIndex(([v]) => v === cur);
      s.onchange = () => pick(options[s.selectedIndex][0]);
      item.append(s);
    } else item.append(el("b", "", options.find(([v]) => v === cur)?.[1] ?? `${cur}`));
    box.append(item);
  };
  if (edit) {
    const item = el("label", "", "name");
    item.append(nameField("pname", l.names[e.id] ?? "", e.name, (v) => {
      const now = layout(), names = { ...now.names };
      if (v && v !== e.name) names[e.id] = v; else delete names[e.id];
      saveLayout({ ...now, names });
    }));
    box.append(item);
  }
  if (edit) {
    const b = state.mes[state.active], item = el("span", "", `on ${b.name} as`);
    item.append(...rowButtons(b, e));
    box.append(item);
  }
  choice("on take", [[true, "restart"], [false, "keep running"]], rs, (v) => set("restart", v),
    rs ? "runs on preview; at the take a fresh copy starts from its first frame" : "goes on air as it runs on preview");
  const rates = CAPS.includes(cap?.fps ?? 0) ? CAPS : [...CAPS, cap.fps];
  choice("frame rate", rates.map((f) => [f, f ? `${f}/s` : "every frame"]), cap?.fps ?? 0,
    (fps) => set("cap", fps ? { fps, blend: cap?.blend ?? true } : undefined));
  if (cap) choice("between renders", [[true, "crossfade"], [false, "hold"]], cap.blend, (blend) => set("cap", { ...cap, blend }));
  choice("resolution", [[1, "full"], [2, "half"], [4, "quarter"]], sc?.div ?? 1,
    (div) => set("scale", div > 1 ? { div, dither: sc?.dither ?? false } : undefined), "a change reloads the patch");
  if (sc) choice("dither", [[false, "off"], [true, "noise"]], sc.dither, (dither) => set("scale", { ...sc, dither }), "a fine noise, so soft gradients show no steps");
  return box;
}
