import type { SoundOutput, SoundOutputs, SoundPart } from "../../generated/index.ts";
import { html, morphChildren } from "../../hosts/dom/dom.ts";
import { nameField, numberInput } from "../../hosts/widgets/widgets.ts";
import { channelChoices, deviceChoices, withNewOutput, withoutOutput, withOutput } from "./model/outputs.ts";
import "./sound-outputs.css";

/** The levels an output can have (dB; sound_outputs.rs). */
const LEVELS = { min: -60, max: 12 };

export interface SoundOutputsActions {
  change(settings: SoundOutputs): void;
  findDevices(): void;
}

/** A line per sound output: its name, device, channel and level; under them the delay, what is open, and what is not heard. */
export class SoundOutputsView {
  readonly #content = html`<div class="sound-outputs__content"></div>`;
  readonly element = html`<section class="sound-outputs"><h3 class="sound-outputs__title">Sound of the songs</h3>${this.#content}</section>`;
  readonly #act: SoundOutputsActions;
  /** As last drawn: what a field changes is changed in this. */
  #settings: SoundOutputs = { outputs: [], delay: 0 };

  constructor(act: SoundOutputsActions) {
    this.#act = act;
  }

  draw({ settings, now }: SoundPart): void {
    this.#settings = settings;
    const button = (label: string, act: () => void) => html`<button class="sound-outputs__button" onclick=${act}>${label}</button>`;
    morphChildren(this.#content, [
      ...settings.outputs.map((output) => this.#line(output, now)),
      html`<div class="sound-outputs__actions">${button("+ output", () => this.#act.change(withNewOutput(this.#settings)))}${button("find devices", () => this.#act.findDevices())}</div>`,
      this.#delay(settings.delay),
      html`<p class="sound-outputs__hint">${now.open ? `Open now: ${now.open}.` : "No device is open: one is while a timeline has a song."} All outputs have to be on one device for now.</p>`,
      ...now.warnings.map((warning) => html`<p class="sound-outputs__warning">${warning}</p>`),
    ]);
  }

  #line(output: SoundOutput, now: SoundPart["now"]): HTMLElement {
    const { id, name, device, channel, level } = output;
    const set = (change: Partial<SoundOutput>) => this.#act.change(withOutput(this.#settings, id, change));
    const chosen = (event: Event) => (event.target as HTMLSelectElement).value;
    const slider = numberInput(LEVELS, level, (value) => set({ level: Math.round(value * 2) / 2 }));
    slider.setAttribute("aria-label", `level of ${name}`);
    return html`<div class="sound-outputs__line" id=${`sound-output-${id}`}>
      ${nameField(name, `Output ${id}`, (typed) => set({ name: typed || `Output ${id}` }))}
      <select class="sound-outputs__select" aria-label=${`device of ${name}`} onchange=${(event: Event) => set({ device: chosen(event) })}>
        ${deviceChoices(now, device).map(({ value, label }) => html`<option value=${value} selected=${value === device}>${label}</option>`)}
      </select>
      <select class="sound-outputs__select" aria-label=${`channel of ${name}`} onchange=${(event: Event) => set({ channel: Number(chosen(event)) })}>
        ${channelChoices(now, output).map((each) => html`<option value=${each} selected=${each === channel}>channel ${each}</option>`)}
      </select>
      <label class="sound-outputs__level">${slider}<span class="sound-outputs__value">${level.toFixed(1)} dB</span></label>
      <button class="sound-outputs__button" aria-label=${`remove ${name}`} title="songs are not heard here any more" onclick=${() => this.#act.change(withoutOutput(this.#settings, id))}>remove</button>
    </div>`;
  }

  #delay(delay: number): HTMLElement {
    const changed = (event: Event) => {
      const typed = parseFloat((event.target as HTMLInputElement).value);
      if (Number.isFinite(typed)) this.#act.change({ ...this.#settings, delay: typed });
    };
    return html`<label class="sound-outputs__delay">Delay <input class="field sound-outputs__number" type="number" step="5" min="-500" max="1000" value=${delay} onchange=${changed}> ms
      <span class="sound-outputs__note">the sound later, when the wall shows the picture late (below 0: earlier)</span></label>`;
  }
}
