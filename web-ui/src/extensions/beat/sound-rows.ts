import type { BeatCommand, BeatPage, Loudness } from "../../generated/index.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import { fillTrack } from "../../hosts/widgets/widgets.ts";
import { decibels } from "./model/beat-words.ts";

export type SendBeat = (command: BeatCommand) => void;

const LEVEL_HINT = "how loud every scene hears the input: set it once at the sound check (a scene's own “audio” is how strongly that scene reacts)";
const AUTO_HINT = "evens out the loudness of the input: a quiet microphone and a loud desk look alike; the slider then corrects it";

/** The input's level in dB (0: as it comes in) with the button that evens it out, and under it how loud the scenes hear it. */
export function levelRow(send: SendBeat) {
  const slide = () => {
    value.textContent = decibels(Number(range.value));
    fillTrack(range);
    send({ do: "sound", level: Number(range.value) });
  };
  const range = html<HTMLInputElement>`<input class="beat-panel__slider" type="range" min="-20" max="40" step="1" title=${LEVEL_HINT} oninput=${slide}>`;
  const value = html`<b class="beat-panel__value"></b>`;
  let evenedOut = false;
  const toggleAuto = () => {
    // (the slider lets go: its range is another one then)
    range.blur();
    send({ do: "sound", autoLevel: !evenedOut });
  };
  const auto = html`<button class="beat-panel__auto-level" title=${AUTO_HINT} onclick=${toggleAuto}>auto</button>`;
  const heard = heardMeter();
  const show = (beat: BeatPage) => {
    evenedOut = beat.autoLevel;
    auto.classList.toggle("beat-panel__auto-level--on", evenedOut);
    value.textContent = decibels(beat.level);
    heard.show(beat);
    if (document.activeElement === range) return;
    [range.min, range.max] = evenedOut ? ["-12", "12"] : ["-20", "40"];
    range.value = String(beat.level);
    fillTrack(range);
  };
  return { elements: ["level", html`<span class="beat-panel__level">${range}${auto}</span>`, value, ...heard.elements], show };
}

/** How loud the scenes hear the input. */
function heardMeter() {
  const bar = html`<i class="beat-panel__meter-bar"></i>`;
  const meter = html`<span class="beat-panel__meter">${bar}</span>`;
  const value = html`<b class="beat-panel__value"></b>`;
  const show = ({ loudness, autoLevel }: BeatPage) => {
    bar.style.width = `${loudness ? (100 * (loudness.peak + 60)) / 60 : 0}%`;
    bar.className = classes("beat-panel__meter-bar", loudness && meterColor(loudness));
    value.textContent = !loudness ? "–" : loudness.clipping ? "too loud" : `${Math.round(loudness.peak)} dB`;
    meter.title = `how loud the scenes hear the input${autoLevel && loudness ? ` (evened out: ${decibels(loudness.gain)})` : ""}`;
  };
  return { elements: [html`<span>heard</span>`, meter, value], show };
}

function meterColor({ clipping, peak }: Loudness): string | false {
  if (clipping) return "beat-panel__meter-bar--clipping";
  return peak > -3 && "beat-panel__meter-bar--hot";
}

/** A time in seconds up to `longest`, finer where it is short. */
export function timeRow(send: SendBeat, { name, hint, longest }: { name: "attack" | "release"; hint: string; longest: number }) {
  const milliseconds = (seconds: number) => `${Math.round(seconds * 1000)} ms`;
  const slide = () => {
    const seconds = Math.max(0.001, longest * Number(range.value) ** 3);
    value.textContent = milliseconds(seconds);
    fillTrack(range);
    send(name === "attack" ? { do: "sound", attack: seconds } : { do: "sound", release: seconds });
  };
  const range = html<HTMLInputElement>`<input class="beat-panel__slider" type="range" min="0" max="1" step="0.005" title=${hint} oninput=${slide}>`;
  const value = html`<b class="beat-panel__value"></b>`;
  const show = (beat: BeatPage) => {
    value.textContent = milliseconds(beat[name]);
    if (document.activeElement === range) return;
    range.value = String(Math.cbrt(beat[name] / longest));
    fillTrack(range);
  };
  return { elements: [name, range, value], show };
}
