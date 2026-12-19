// The top line's MEs (what is on air and next, how it plays) and the red bar over everything: what is wrong now.
import { $, el, post } from "../common.js";
import { act } from "./link.js";
import { nameOf } from "./layout.js";
import { recordLoad, renderHealth } from "./health.js";
import { percent } from "./widgets.js";

/** the red bar: what is wrong now in any ME; failed outputs come back by themselves, a button tries them at once */
let alarmShown = "";
function renderAlarm(s) {
  const lines = s.mes.flatMap((b) => [...(b.error ? ["stopped: " + b.error] : []), ...(b.warnings ?? [])].map((w) => `${b.name}: ${w}`));
  if (s.setupOffAir) lines.unshift("DeckLink setup is running (outputs page): the DeckLink outputs are off air until it ends");
  const black = s.mes.findIndex((b) => b.ftbOn || b.ftb > 0);
  if (black >= 0) lines.unshift(`${s.mes[black].name} is faded to black (FTB)`);
  const down = s.mes.some((b) => b.down?.length);
  const rate = s.mes.findIndex((b) => b.wrongHz);
  const key = JSON.stringify([lines, down, rate, s.mes[rate]?.wrongHz, s.mes[rate]?.targetFps]);
  // rebuilt only when it changes (a tap on the button must not lose it); the countdown alone every second
  if (key === alarmShown) return renderRetry(s);
  alarmShown = key;
  const box = $("alarm");
  box.hidden = lines.length === 0;
  const what = el("div", "what");
  what.append(...lines.map((l) => el("div", "", l)));
  box.replaceChildren(what);
  if (black >= 0) {
    const up = el("button", "", "fade up");
    up.onclick = () => act("ftb", { me: black });
    box.append(up);
  }
  if (rate >= 0) {
    const b = s.mes[rate], fps = +b.targetFps.toFixed(2), hz = Math.round(b.wrongHz);
    const display = el("button", "", `display → ${fps} Hz`), show = el("button", "", `show → ${hz} fps`);
    display.title = "the output display goes black for a moment";
    show.title = "until the switcher ends; for good: \"fps\" in show.json";
    display.onclick = () => act("displayrate", { me: rate });
    show.onclick = () => act("showrate", { me: rate });
    box.append(display, show);
  }
  if (!down) return;
  const when = el("span", "");
  when.id = "retryin";
  const again = el("button", "", "try now");
  again.title = "an ME's DeckLink outputs restart together: black for about a second";
  again.onclick = () => {
    again.disabled = true;
    post("/api/outputs", { retry: true })
      .then((r) => r.json())
      .then((r) => { if (!r.ok) $("hint").textContent = "not tried: " + r.error; })
      .catch(() => { $("hint").textContent = "switcher not reachable"; })
      .finally(() => { again.disabled = false; });
  };
  box.append(when, again);
  renderRetry(s);
}
function renderRetry(s) {
  const t = s.mes.filter((b) => b.down?.length).map((b) => b.retryIn ?? 0);
  if (t.length) $("retryin").textContent = Math.min(...t) > 0 ? `trying again in ${Math.min(...t)} s` : "trying again now…";
}

/** per ME: what is on air and next (a tap makes it the active one), how it plays (a tap: the last minute) */
export function renderMes(s) {
  renderAlarm(s);
  const box = $("mebar");
  while (box.children.length > s.mes.length) box.children[box.children.length - 1].remove();
  while (box.children.length < s.mes.length) {
    const i = box.children.length, d = el("div", "me"), b = el("button", "mename");
    b.onclick = () => act("me", { me: i });
    const h = el("button", "hb");
    h.title = "dropped frames in the last minute (red: it stutters now) · load. Tap: the last minute";
    h.onclick = () => $("more").onclick();
    d.append(b, h);
    box.append(d);
  }
  s.mes.forEach((b, i) => {
    const d = box.children[i], mixing = b.mix != null;
    d.classList.toggle("active", i === s.active);
    const on = (cls, tag, p) => { const x = el("span", "on"); x.append(el("span", "tag " + cls, tag), " " + (p ? nameOf(p.name) : "black")); return x; };
    const t = [el("span", "name", b.name), on("pgm", mixing ? `${Math.round(b.mix * 100)}%` : "PGM", b.pgm), on(mixing ? "pgm" : "pvw", "PVW", b.pvw)];
    (b.keys ?? []).forEach((k, n) => { if (k.level > 0) t.push(el("span", "tag pgm", `KEY ${n + 1}`)); });
    if (b.automix) t.push(el("span", "tag warn", "AUTOMIX"));
    if (b.loading?.length) t.push(el("span", "tag warn", "loading"));
    d.children[0].replaceChildren(...t);
    recordLoad(b);
    const hb = d.children[1], h = b.health, lost = h?.dropped ?? 0;
    hb.className = "hb" + (h && !h.smooth ? " bad" : lost ? " had" : "");
    hb.replaceChildren(el("b", "", `${lost} dropped`), " · " + (h?.headroom != null ? percent(1 - h.headroom) : "–"));
  });
  const mes = $("mes");
  if (mes.children.length !== s.mes.length) mes.replaceChildren(...s.mes.map((b, i) => { const x = el("button", "", b.name); x.title = b.name; x.onclick = () => act("me", { me: i }); return x; }));
  [...mes.children].forEach((x, i) => x.classList.toggle("on", i === s.active));
  if (!$("flymore").hidden) renderHealth(s);
}
