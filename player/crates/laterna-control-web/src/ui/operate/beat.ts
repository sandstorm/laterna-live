// Sound and tempo: one button in the top bar (does sound come in, the bar's beats, the tempo), TAP over CUT, the rest (tempo by hand, the sound input, attack and release) in a flyout.
// Built once, with the first beat the show sends; every state then updates it.
import { byId, html, fragment, classes } from "../common.ts";
import type { BeatCommand, BeatPage } from "../generated/index.ts";
import { send } from "./link.ts";
import { openFlyout } from "./flyout.ts";
import { fillTrack } from "./widgets.ts";

const BANDS = ["bass", "mid", "high", "all"];

/** the beat as last told, to go on from between two states */
let beatAt: { beat: number | null; bpm: number | null; t: number } | null = null;
/** updates the beat's elements; null until they are built */
let updateBeat: ((b: BeatPage) => void) | null = null;


/** A menu's options ([value, label]), one chosen. */
function setOptions(menu: HTMLSelectElement, options: [string, string][], value: string): void {
  menu.replaceChildren(...options.map(([v, label]) => html`<option value=${v}>${label}</option>`));
  menu.value = value;
}

/** The four dots of the bar, lit one after the other with the beat (on every animation frame). */
function beatDots(): HTMLElement {
  const dots = html`<span class="dots"><i></i><i></i><i></i><i></i></span>`;
  const tick = () => {
    const now = beatAt && beatAt.beat != null && beatAt.bpm != null ? beatAt.beat + ((performance.now() - beatAt.t) / 60000) * beatAt.bpm : null;
    [...dots.children].forEach((dot, k) => {
      const lit = now != null && Math.floor(((now % 4) + 4) % 4) === k && now - Math.floor(now) < 0.6;
      dot.classList.toggle("lit", lit);
    });
    requestAnimationFrame(tick);
  };
  tick();
  return dots;
}

/** A button that tells the show `beat()`. */
function sayButton(text: string, title: string, beat: () => BeatCommand): HTMLButtonElement {
  return html<HTMLButtonElement>`<button title=${title} onclick=${() => send(beat())}>${text}</button>`;
}

/** A slider for a time in seconds up to `max`, finer where it is short: its name, the slider and the value;
 *  `show(seconds)` puts the show's value on it. */
function timeSlider(name: "attack" | "release", title: string, max: number): { parts: DocumentFragment; show: (seconds: number) => void } {
  const seconds = () => Math.max(0.001, max * Number(range.value) ** 3);
  const milliseconds = (s: number) => `${Math.round(s * 1000)} ms`;
  /** Sends the time while the slider is dragged. */
  const slide = () => {
    value.textContent = milliseconds(seconds());
    send(name === "attack" ? { do: "sound", attack: seconds() } : { do: "sound", release: seconds() });
  };
  const range = html<HTMLInputElement>`<input type="range" min="0" max="1" step="0.005" title=${title} oninput=${slide}>`;
  const value = html`<b></b>`;
  const show = (s: number) => {
    if (document.activeElement !== range) {
      range.value = String(Math.cbrt(s / max));
      fillTrack(range);
    }
    value.textContent = milliseconds(s);
  };
  return { parts: fragment`${name}${range}${value}`, show };
}

/** A slider for the input's level in dB, 0: as it comes in, with the button that evens it out, and the meter of what the scenes
 *  hear; `show(beat)` puts the show's values on them. */
function levelSlider(): { parts: DocumentFragment; show: (b: BeatPage) => void } {
  const decibels = (level: number) => `${level > 0 ? "+" : ""}${Math.round(level)} dB`;
  /** Sends the level while the slider is dragged. */
  const slide = () => {
    value.textContent = decibels(Number(range.value));
    send({ do: "sound", level: Number(range.value) });
  };
  const hint = "how loud every scene hears the input: set it once at the sound check (a scene's own “audio” is how strongly that scene reacts)";
  const range = html<HTMLInputElement>`<input type="range" min="-20" max="40" step="1" title=${hint} oninput=${slide}>`;
  const value = html`<b></b>`;
  const auto = html<HTMLButtonElement>`<button title="evens out the loudness of the input: a quiet microphone and a loud desk look alike; the slider then corrects it">auto</button>`;
  /** Evened out or not, the other way than now; the slider lets go, its range is another. */
  auto.onclick = () => {
    range.blur();
    send({ do: "sound", autoLevel: !auto.classList.contains("on") });
  };
  const bar = html`<i></i>`;
  const heard = html`<b></b>`;
  const show = (b: BeatPage) => {
    auto.classList.toggle("on", b.autoLevel);
    if (document.activeElement !== range) {
      [range.min, range.max] = b.autoLevel ? ["-12", "12"] : ["-20", "40"];
      range.value = String(b.level);
      fillTrack(range);
    }
    value.textContent = decibels(b.level);
    const loud = b.loudness;
    bar.style.width = `${loud ? (100 * (loud.peak + 60)) / 60 : 0}%`;
    bar.className = loud?.clipping ? "clip" : loud && loud.peak > -3 ? "hot" : "";
    heard.textContent = !loud ? "–" : loud.clipping ? "too loud" : `${Math.round(loud.peak)} dB`;
    meter.title = "how loud the scenes hear the input" + (b.autoLevel && loud ? ` (evened out: ${decibels(loud.gain)})` : "");
  };
  const meter = html`<span class="meter">${bar}</span>`;
  return { parts: fragment`level<span class="levelrow">${range}${auto}</span>${value}<span>heard</span>${meter}${heard}`, show };
}

/** What the tempo follows, in words. */
function tempoSays(b: BeatPage): string {
  if (!b.auto) return "set by hand (TAP or typed): “auto” follows the sound again";
  if (!b.input) return "choose a sound input below, or TAP";
  if (b.error || b.silent) return "no sound to follow";
  if (b.bpm == null) return "listening: the first tempo takes about 4 seconds of music";
  if (b.confidence < 0.15) return "keeps the tempo: no clear beat right now";
  return `follows the sound (${Math.round(b.confidence * 100)} % sure)`;
}

/** The channel choices of an input with `n` channels: all, each, each pair; the one set stays a choice. */
function channelOptions(n: number, current: string): [string, string][] {
  const options: [string, string][] = [["", "all"]];
  for (let k = 1; k <= n; k++) options.push([`${k}`, `${k}`]);
  for (let k = 1; k < n; k += 2) options.push([`${k}-${k + 1}`, `${k} + ${k + 1}`]);
  if (!options.some(([v]) => v === current)) options.push([current, current]);
  return options;
}

/** Builds the top bar's button, TAP and the flyout; returns how to update them. */
function buildBeat(): (b: BeatPage) => void {
  const panel = byId("flybeat");

  /** Opens the flyout (the show then sends the sound inputs). */
  const openPanel = () => {
    if (openFlyout(panel, opener)) send({ do: "findInputs" });
  };
  /** A tap along with the music. */
  const tapAlong = (ev: PointerEvent) => {
    ev.preventDefault();
    send({ do: "tap" });
  };
  const tempo = html`<span class="bpm">–</span>`;
  /** bass, mid and highs, small */
  const comesIn = html`<span class="in"><i></i><i></i><i></i></span>`;
  const opener = html`<button class="opens" title="tempo, sound input, level, attack and release" onclick=${openPanel}>${comesIn}${beatDots()}${tempo}<small>BPM</small></button>`;
  byId("beat").replaceChildren(opener);
  byId("tap").onpointerdown = tapAlong;

  /** A typed tempo, from 20 bpm on. */
  const typeTempo = () => {
    if (Number(bpm.value) >= 20) send({ do: "bpm", bpm: Number(bpm.value) });
    bpm.blur();
  };
  /** Another sound input: all its channels. */
  const chooseInput = () => send({ do: "sound", input: input.value, channels: "" });
  /** Other channels of the input. */
  const chooseChannels = () => send({ do: "sound", channels: channels.value });
  const bpm = html<HTMLInputElement>`<input type="number" min="20" max="400" step="any" inputmode="decimal"
    title="the tempo, beats a minute (a typed one turns auto off)" onchange=${typeTempo}>`;
  const auto: HTMLButtonElement = sayButton("auto", "the tempo follows the sound", () => ({ do: "autoTempo", on: !auto.classList.contains("on") }));
  const levels = html`<div class="levels">${BANDS.map((band) => html`<span><i></i><b>${band}</b></span>`)}</div>`;
  const input = html<HTMLSelectElement>`<select onchange=${chooseInput}></select>`;
  const channels = html<HTMLSelectElement>`<select onchange=${chooseChannels}></select>`;
  const level = levelSlider();
  const attack = timeSlider("attack", "how fast animated values go up", 1);
  const release = timeSlider("release", "how fast they go down again", 3);
  const error = html`<div class="err"></div>`;
  const says = html`<div class="says"></div>`;
  panel.replaceChildren(fragment`
    <h4>Tempo</h4>
    <div class="tempo">
      ${bpm}
      ${sayButton("÷2", "half the tempo", () => ({ do: "scale", scale: "half" }))}
      ${sayButton("×2", "twice the tempo", () => ({ do: "scale", scale: "double" }))}
      ${sayButton("1 = now", "now is the one (beat 1)", () => ({ do: "resync" }))}
      ${auto}
    </div>
    ${says}
    <h4>Sound</h4>
    ${levels}
    <div class="listen">input${input}channels${channels}${level.parts}${attack.parts}${release.parts}</div>
    ${error}
  `);

  /** the inputs and channels offered (built again only when they change: an open menu stays) */
  let offered = "";
  return (b) => {
    tempo.textContent = (b.bpm == null ? "–" : b.bpm.toFixed(1));
    [...comesIn.children].forEach((bar, k) => ((bar as HTMLElement).style.height = `${Math.round(b.levels[k] * 100)}%`));
    // (no sound where the tempo should come from it: to be seen without opening this)
    const deaf = b.auto && b.input && (b.error || b.silent);
    tempo.className = classes("bpm", !!deaf && "deaf");
    if (panel.hidden) return;
    if (document.activeElement !== bpm) bpm.value = b.bpm == null ? "" : b.bpm.toFixed(1);
    auto.classList.toggle("on", b.auto);
    [...levels.children].forEach((level, k) => {
      (level.children[0] as HTMLElement).style.height = `${Math.round(b.levels[k] * 100)}%`;
    });
    level.show(b);
    attack.show(b.attack);
    release.show(b.release);
    const silentText = `“${b.input}” is silent: is something playing into it? macOS must also allow the terminal the microphone (System Settings › Privacy & Security › Microphone).`;
    error.textContent = b.error ?? (b.silent ? silentText : "");
    says.textContent = tempoSays(b);
    const devicesNow = JSON.stringify([b.devices, b.input, b.channels]);
    if (devicesNow === offered) return;
    offered = devicesNow;
    const known = b.devices.some((d) => d.name === b.input);
    const inputs: [string, string][] = [["", "none"], ...b.devices.map((d): [string, string] => [d.name, d.name])];
    if (b.input && !known) inputs.push([b.input, b.input + " (not there)"]);
    setOptions(input, inputs, b.input);
    const channelCount = b.devices.find((d) => d.name === b.input)?.channels ?? 0;
    setOptions(channels, channelOptions(channelCount, b.channels), b.channels);
  };
}

/** Shows the beat the show sends. */
export function renderBeat(b: BeatPage | null): void {
  if (!b) return;
  updateBeat ??= buildBeat();
  beatAt = { beat: b.beat, bpm: b.bpm, t: performance.now() };
  updateBeat(b);
}
