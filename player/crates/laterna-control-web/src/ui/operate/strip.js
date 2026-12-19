// SEL: the selected patch's controls (values live wherever it runs, saved per patch; 14 preset
// slots: tap recalls, hold stores; reset; 🎲 picks new floats, colours and points within their ranges)
import { $, el } from "../common.js";
import { message, redraw } from "./link.js";
import { layout, nameOf, restartOf } from "./layout.js";
import { control, editing, stopEditing, hasFader, AUDIO } from "./controls.js";
import { settings, setsOpen } from "./settings.js";
import { followText } from "./follow.js";
import { costText } from "./health.js";
import { closeFly } from "./flyout.js";

export let selected = (() => { try { return localStorage.getItem("cn-sel"); } catch (e) { return null; } })();
let stripShown = "";
// the SEL patch is the show's (shared with any other control surface): a pick here goes there, one there comes here
let serverSel, selSentAt = 0;
export function select(id) {
  serverSel = id;
  selSentAt = Date.now();
  message({ sel: id });
  keepSel(id);
  redraw();
}
/** the show's SEL from a state: taken over (the page's own pick goes there first if the show has none) */
export function syncSel(s) {
  const now = s.sel ?? null;
  if (serverSel === undefined) {
    serverSel = now;
    if (now === null && selected) { serverSel = selected; message({ sel: selected }); }
    else if (now !== selected) keepSel(now);
    return;
  }
  if (now === serverSel || Date.now() - selSentAt < 500) return; // ours on its way
  serverSel = now;
  keepSel(now);
}
function keepSel(id) {
  selected = id;
  try { id ? localStorage.setItem("cn-sel", id) : localStorage.removeItem("cn-sel"); } catch (e) {}
  stripShown = "";
}

/** a preset slot: tap recalls, holding 0.6 s stores the current values */
function slotButton(e, k) {
  const bt = el("button", "slot", String(k));
  let t = null, stored = false;
  const stop = () => { clearTimeout(t); t = null; bt.classList.remove("holding"); };
  bt.onpointerdown = (ev) => {
    ev.preventDefault();
    stored = false;
    bt.classList.add("holding");
    t = setTimeout(() => {
      stop();
      stored = true;
      message({ preset: { id: e.id, slot: k, op: "store" } });
      bt.classList.add("flash");
      setTimeout(() => bt.classList.remove("flash"), 300);
    }, 600);
  };
  bt.onpointerup = () => {
    const was = t !== null;
    stop();
    if (was && !stored) message({ preset: { id: e.id, slot: k, op: "recall" } });
  };
  bt.onpointerleave = bt.onpointercancel = stop;
  bt.oncontextmenu = (ev) => ev.preventDefault();
  bt.title = "tap: recall · hold: store";
  return bt;
}

export function renderStrip(s) {
  const box = $("strip");
  const e = s.entries.find((x) => x.id === selected);
  for (const b of $("grid").querySelectorAll(".selb")) {
    b.classList.toggle("on", b.dataset.sel === selected);
  }
  if (!e) {
    box.hidden = true;
    stripShown = "";
    if (!$("flyfollow").hidden) closeFly();
    return;
  }
  box.hidden = false;
  const l = layout();
  // (of what a value follows only its button shows something: not rebuilt while the ends are dragged)
  const key = JSON.stringify((e.params ?? []).map((p) => followText(e.anims?.[p.name]))) + JSON.stringify([e.id, l.names[e.id], setsOpen, restartOf(l, e), l.cap[e.id], l.scale[e.id], l.vis, s.active]) + JSON.stringify(e.params) + e.paramsKnown + JSON.stringify(e.images ?? null) + (s.mes[s.active]?.size ?? "");
  if (key !== stripShown) {
    stripShown = key;
    stopEditing();
    const head = el("div", "shead");
    // beside the presets: the name with the cost, below it the settings
    const name = el("div", "sname"), line = el("div", "sline");
    line.append(el("b", "", nameOf(e.id)), el("span", "skind", e.kind), el("span", "scost"));
    name.append(line, settings(e, false));
    const slots = el("div", "slots");
    const reset = el("button", "reset", "reset");
    reset.title = "the patch's own values, nothing follows the beat";
    reset.onclick = () => message({ reset: e.id });
    const rnd = el("button", "rnd", "🎲");
    rnd.title = "new floats, colours and points within their ranges";
    rnd.onclick = () => message({ randomize: e.id });
    for (let k = 1; k <= 14; k++) { slots.append(slotButton(e, k)); if (k === 7) slots.append(rnd); }
    slots.append(reset);
    const close = el("button", "sbtn", "✕");
    close.onclick = () => select(null);
    head.append(name, slots);
    if (e.edit) {
      const ed = el("a", "sbtn", "edit ↗");
      ed.href = e.edit; ed.target = "_blank";
      head.append(ed);
    }
    head.append(close);
    // all side by side: the faders in the patch's order, as on the APC, then the other controls
    const faders = el("div", "faders"), others = [];
    for (const p of e.params ?? []) {
      const c = control(e, p);
      c.dataset.name = p.name;
      if (hasFader(p)) faders.append(c);
      else { c.classList.add("other", p.kind); others.push(c); }
    }
    faders.append(...others);
    // (over the faders: they stay where they are)
    if (setsOpen) head.append(settings(e, true));
    box.replaceChildren(head, faders);
    if (!(e.params ?? []).some((p) => p.name !== AUDIO)) {
      box.append(el("p", "dim", e.kind !== "cables" ? "No controls." : !e.paramsKnown ? "Its variables show here once it has loaded (cue it)."
        : "No controls: this patch has no variables. Add them in the editor (Ops.Vars.VarSetNumber / Bool / String) and read them where needed."));
      
    }
  }
  const cost = box.querySelector(".scost");
  cost.textContent = cost.title = costText(e);
  // the values (as the show has them; the control in hand stays as it is)
  for (const c of box.querySelectorAll(".ctrl")) {
    const p = (e.params ?? []).find((q) => q.name === c.dataset.name);
    if (!p || c.dataset.name === editing) continue;
    c.sync(e.animValues?.[p.name] ?? e.values?.[p.name] ?? p.default, e.hues?.[p.name]);
  }
  box.querySelectorAll(".slots .slot").forEach((b, k) => b.classList.toggle("full", !!e.presets?.[k]));
}
