import type { BeatCommand, BeatPage } from "../../generated/index.ts";
import { html } from "../../hosts/dom/dom.ts";
import { channelOptions, inputOptions, MUSIC_PLAYER, soundProblem, tempoInWords, type Option } from "./model/beat-words.ts";
import { levelRow, timeRow, type SendBeat } from "./sound-rows.ts";
import "./beat-panel.css";

const BANDS = ["bass", "mid", "high", "all"];

/** The tempo by hand, the sound input with its level, and how fast animated values follow it. Built once; `show` puts the
 *  show's values on it, but never on what is being typed, dragged or chosen. */
export class BeatPanel {
  readonly element: HTMLElement;
  readonly #parts: readonly { show(beat: BeatPage): void }[];

  constructor(send: SendBeat) {
    const tempo = tempoRow(send);
    const says = textLine("beat-panel__says", tempoInWords);
    const levels = levelBars();
    const inputs = inputMenus(send);
    const level = levelRow(send);
    const attack = timeRow(send, { name: "attack", hint: "how fast animated values go up", longest: 1 });
    const release = timeRow(send, { name: "release", hint: "how fast they go down again", longest: 3 });
    const problem = textLine("beat-panel__problem", soundProblem);
    this.#parts = [tempo, says, levels, inputs, level, attack, release, problem];
    this.element = html`<div class="beat-panel">
      <h4>Tempo</h4>
      ${tempo.element}${says.element}
      <h4>Sound</h4>
      ${levels.element}
      <div class="beat-panel__sound">${inputs.elements}${level.elements}${attack.elements}${release.elements}</div>
      ${problem.element}
    </div>`;
  }

  show(beat: BeatPage): void {
    for (const part of this.#parts) part.show(beat);
  }
}

/** The tempo typed, halved, doubled, set to beat 1, or following the sound. */
function tempoRow(send: SendBeat) {
  /** (from 20 beats a minute on) */
  const typed = () => {
    if (Number(bpm.value) >= 20) send({ do: "bpm", bpm: Number(bpm.value) });
    bpm.blur();
  };
  const bpm = html<HTMLInputElement>`<input class="beat-panel__bpm" type="number" min="20" max="400" step="any" inputmode="decimal"
    title="the tempo, beats a minute (a typed one turns auto off)" onchange=${typed}>`;
  const button = (text: string, hint: string, command: () => BeatCommand) => html`<button class="beat-panel__tempo-button" title=${hint} onclick=${() => send(command())}>${text}</button>`;
  let follows = false;
  const auto = button("auto", "the tempo follows the sound", () => ({ do: "autoTempo", on: !follows }));
  const element = html`<div class="beat-panel__tempo">
    ${bpm}
    ${button("÷2", "half the tempo", () => ({ do: "scale", scale: "half" }))}
    ${button("×2", "twice the tempo", () => ({ do: "scale", scale: "double" }))}
    ${button("1 = now", "now is the one (beat 1)", () => ({ do: "resync" }))}
    ${auto}
  </div>`;
  const show = (beat: BeatPage) => {
    follows = beat.auto;
    auto.classList.toggle("beat-panel__tempo-button--on", follows);
    if (document.activeElement !== bpm) bpm.value = beat.bpm == null ? "" : beat.bpm.toFixed(1);
  };
  return { element, show };
}

/** A line of text about the beat. */
function textLine(name: string, text: (beat: BeatPage) => string) {
  const element = html`<div class=${name}></div>`;
  return { element, show: (beat: BeatPage) => void (element.textContent = text(beat)) };
}

/** How strong each band is now. */
function levelBars() {
  const bars = BANDS.map(() => html`<i class="beat-panel__band-level"></i>`);
  const element = html`<div class="beat-panel__bands">${BANDS.map((band, k) => html`<span class="beat-panel__band">${bars[k]}<b class="beat-panel__band-name">${band}</b></span>`)}</div>`;
  const show = (beat: BeatPage) => bars.forEach((bar, k) => (bar.style.height = `${Math.round(beat.levels[k] * 100)}%`));
  return { element, show };
}

/** The sound input and its channels. */
function inputMenus(send: SendBeat) {
  // (another input: all its channels)
  const input = html<HTMLSelectElement>`<select class="beat-panel__menu" onchange=${() => send({ do: "sound", input: input.value, channels: "" })}></select>`;
  const channels = html<HTMLSelectElement>`<select class="beat-panel__menu" onchange=${() => send({ do: "sound", channels: channels.value })}></select>`;
  let offered = "";
  const show = (beat: BeatPage) => {
    // (built again only when the choices change: an open menu stays)
    const offers = JSON.stringify([beat.devices, beat.input, beat.channels]);
    if (offers === offered) return;
    offered = offers;
    setOptions(input, inputOptions(beat), beat.input);
    setOptions(channels, channelOptions(beat), beat.channels);
    channels.disabled = beat.input === MUSIC_PLAYER;
  };
  return { elements: ["input", input, "channels", channels], show };
}

function setOptions(menu: HTMLSelectElement, options: Option[], chosen: string): void {
  menu.replaceChildren(...options.map(([value, label]) => html`<option value=${value}>${label}</option>`));
  menu.value = chosen;
}
