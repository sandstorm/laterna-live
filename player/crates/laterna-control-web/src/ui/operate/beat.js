// The beat: tempo and TAP in the top line, the rest (tempo by hand, the sound input, attack and release) in a flyout.
import { $, el } from "../common.js";
import { message } from "./link.js";
import { fly } from "./flyout.js";
import { fillTrack } from "./widgets.js";

/** the beat as last told, to go on from between two states */
let beatAt = null;
let beatUi = null;

function beatBar() {
  const box = $("beat"), panel = $("flybeat"), say = (m) => message({ beat: m });
  const button = (text, title, m) => { const b = el("button", "", text); b.title = title; b.onclick = () => say(m()); return b; };
  const dots = el("span", "dots");
  for (let k = 0; k < 4; k++) dots.append(el("i"));
  // the top line: the beat, the tempo (a tap: the flyout), TAP
  const shown = el("button", "bpm", "–");
  shown.title = "tempo, sound input, attack and release";
  shown.onclick = () => { if (fly(panel, shown)) say({ look: true }); };
  const tap = el("button", "", "TAP");
  tap.title = "tap along: sets the tempo (from 4 taps on it turns auto off)";
  tap.onpointerdown = (ev) => { ev.preventDefault(); say({ tap: true }); };
  box.replaceChildren(dots, shown, tap);
  // the flyout
  const bpm = el("input");
  bpm.type = "number"; bpm.min = 20; bpm.max = 400; bpm.step = "any"; bpm.inputMode = "decimal";
  bpm.title = "the tempo, beats a minute (a typed one turns auto off)";
  bpm.onchange = () => { if (+bpm.value >= 20) say({ bpm: +bpm.value }); bpm.blur(); };
  const auto = button("auto", "the tempo follows the sound", () => ({ auto: !auto.classList.contains("on") }));
  const tempo = el("div", "tempo");
  tempo.append(bpm, button("÷2", "half the tempo", () => ({ scale: 0.5 })), button("×2", "twice the tempo", () => ({ scale: 2 })), button("1 = now", "now is the one (beat 1)", () => ({ resync: true })), auto);
  const levels = el("div", "levels");
  for (const n of ["bass", "mid", "high", "all"]) { const s = el("span"); s.append(el("i"), el("b", "", n)); levels.append(s); }
  const more = el("div", "listen");
  const input = el("select"), channels = el("select");
  input.onchange = () => say({ input: input.value, channels: "" });
  channels.onchange = () => say({ channels: channels.value });
  more.append("input", input, "channels", channels);
  const slider = (name, title, max) => {
    const r = el("input"), b = el("b");
    r.type = "range"; r.min = 0; r.max = 1; r.step = 0.005;
    r.title = title;
    // finer where it is short
    const secs = () => Math.max(0.001, max * r.value ** 3);
    r.oninput = () => { b.textContent = `${Math.round(secs() * 1000)} ms`; say({ [name]: secs() }); };
    more.append(name, r, b);
    return (v) => { if (document.activeElement !== r) { r.value = Math.cbrt(v / max); fillTrack(r); } b.textContent = `${Math.round(v * 1000)} ms`; };
  };
  const attack = slider("attack", "how fast animated values go up", 1), release = slider("release", "how fast they go down again", 3);
  const err = el("div", "err"), says = el("div", "says");
  panel.replaceChildren(el("h4", "", "Tempo"), tempo, says, el("h4", "", "Sound"), levels, more, err);
  let offered = "";
  const pick = (sel, options, value) => {
    sel.replaceChildren(...options.map(([v, t]) => { const o = el("option", "", t); o.value = v; return o; }));
    sel.value = value;
  };
  beatUi = (b) => {
    shown.textContent = b.bpm == null ? "– bpm" : b.bpm.toFixed(1);
    // (no sound where the tempo should come from it: to be seen without opening this)
    const deaf = b.auto && b.input && (b.error || b.silent);
    shown.classList.toggle("deaf", !!deaf);
    shown.classList.toggle("hand", !b.auto);
    if (panel.hidden) return;
    if (document.activeElement !== bpm) bpm.value = b.bpm == null ? "" : b.bpm.toFixed(1);
    auto.classList.toggle("on", b.auto);
    [...levels.children].forEach((s, k) => { s.children[0].style.height = `${Math.round(b.levels[k] * 100)}%`; });
    attack(b.attack);
    release(b.release);
    err.textContent = b.error ?? (b.silent ? `“${b.input}” is silent: is something playing into it? macOS must also allow the terminal the microphone (System Settings › Privacy & Security › Microphone).` : "");
    says.textContent = !b.auto ? "set by hand (TAP or typed): “auto” follows the sound again" : !b.input ? "choose a sound input below, or TAP" : b.error || b.silent ? "no sound to follow"
      : b.bpm == null ? "listening: the first tempo takes about 4 seconds of music" : b.confidence < 0.15 ? "keeps the tempo: no clear beat right now" : `follows the sound (${Math.round(b.confidence * 100)} % sure)`;
    const key = JSON.stringify([b.devices, b.input, b.channels]);
    if (key === offered) return;
    offered = key;
    const known = b.devices.some((d) => d.name === b.input);
    pick(input, [["", "none"], ...b.devices.map((d) => [d.name, d.name]), ...(b.input && !known ? [[b.input, b.input + " (not there)"]] : [])], b.input);
    const n = b.devices.find((d) => d.name === b.input)?.channels ?? 0, ch = [["", "all"]];
    for (let k = 1; k <= n; k++) ch.push([`${k}`, `${k}`]);
    for (let k = 1; k < n; k += 2) ch.push([`${k}-${k + 1}`, `${k} + ${k + 1}`]);
    if (!ch.some(([v]) => v === b.channels)) ch.push([b.channels, b.channels]);
    pick(channels, ch, b.channels);
  };
  const tick = () => {
    const now = beatAt && beatAt.beat != null ? beatAt.beat + (performance.now() - beatAt.t) / 60000 * beatAt.bpm : null;
    [...dots.children].forEach((d, k) => d.classList.toggle("lit", now != null && Math.floor(((now % 4) + 4) % 4) === k && now - Math.floor(now) < 0.6));
    requestAnimationFrame(tick);
  };
  tick();
}
export function renderBeat(b) {
  if (!b) return;
  if (!beatUi) beatBar();
  beatAt = { beat: b.beat, bpm: b.bpm, t: performance.now() };
  beatUi(b);
}
