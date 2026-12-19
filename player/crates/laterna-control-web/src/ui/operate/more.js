// Behind ⋯: the links, AUTO's rate, the keys, the APC, automix, the switches for the computer's windows, health and the log.
import { $, el } from "../common.js";
import { state, act } from "./link.js";
import { nameOf } from "./layout.js";
import { renderHealth } from "./health.js";
import { fly } from "./flyout.js";

/** per key: its source, armed / on air, the level, the rate (switching happens in the grid's KEY rows) */
export function renderKeys(b) {
  const box = $("keylayers");
  const ds = b.keys ?? [];
  if (box.children.length !== ds.length) {
    box.replaceChildren(...ds.map((_, k) => {
      const d = el("div", "keylayer");
      const bar = el("div", "bar"); bar.append(el("div"));
      const rate = el("div", "rate");
      const dn = el("button", "", "−"), up = el("button", "", "+");
      dn.onclick = () => act("keyrate-", { key: k });
      up.onclick = () => act("keyrate+", { key: k });
      rate.append(dn, el("div", "val"), up);
      d.append(el("div", "title"), bar, rate);
      return d;
    }));
  }
  ds.forEach((k, n) => {
    const d = box.children[n];
    const st = k.level > 0 ? el("span", "state air", "ON AIR") : k.tie ? el("span", "state armed", "ARMED") : "";
    d.querySelector(".title").replaceChildren(`KEY ${n + 1} · `, el("b", "", k.src ? nameOf(k.src) : "no source"), st);
    d.querySelector(".bar > div").style.width = `${k.level * 100}%`;
    d.querySelector(".rate .val").textContent = `${k.rate.toFixed(2)} s`;
  });
}

/** AUTO's rate, automix, the switches, the log */
export function renderMore(s, b) {
  $("rate").textContent = $("autorate").textContent = `${b.rate.toFixed(2)} s`;
  [...$("automix").children].forEach((x) => x.classList.toggle("on", +x.dataset.beats === b.automix));
  $("reloadpgm").classList.toggle("on", s.reloadPgm);
  $("reloadpgm").hidden = !s.editor && !s.entries.some((e) => e.kind !== "cables");
  $("ontop").classList.toggle("on", s.onTop);
  $("ontop").hidden = !s.multiview;
  const log = $("log");
  const atEnd = log.scrollTop + log.clientHeight >= log.scrollHeight - 4;
  const text = s.log.join("\n");
  if (log.textContent !== text) {
    log.textContent = text;
    if (atEnd) log.scrollTop = log.scrollHeight;
  }
}

$("ratedn").onclick = () => act("rate-");
$("rateup").onclick = () => act("rate+");
$("reloadpgm").onclick = () => act("reloadpgm");
$("ontop").onclick = () => act("ontop");
for (const n of [0, 8, 16, 32, 64]) {
  const x = el("button", "", n ? `${n} beats` : "off");
  x.dataset.beats = n;
  x.onclick = () => act("automix", { value: n });
  $("automix").append(x);
}
$("output").onclick = () => act("output");
$("fullscreen").onclick = () => act("fullscreen");
$("rescan").onclick = () => act("rescan");
$("more").onclick = () => { if (state) renderHealth(state); fly($("flymore"), $("more")); };
