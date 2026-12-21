import type { Animation, AnimationEnd, Param } from "../../generated/index.ts";
import { formatValue, fromHex, toHex } from "../../core/values/values.ts";
import { fragment, html } from "../../hosts/dom/dom.ts";
import { numberInput, segmented } from "../../hosts/widgets/widgets.ts";
import { BANDS, BEATS, curvesFor, hasEnds, inMode, MODES, movesFor, steps, type BeatAnimation, type Mode, type Options, type SoundAnimation } from "./model/animation.ts";
import "./animations.css";

/** What is edited, and who hears of it. */
export interface Edited {
  readonly param: Param;
  /** What moves the value now (null: it is fixed). */
  readonly animation: Animation | null;
  /** Where a new animation starts. */
  readonly value: Param["default"];
  /** With every choice and every step of an end. */
  onChange(animation: Animation | null): void;
  /** After it was drawn again: it may have another height. */
  onDraw(): void;
}

/**
 * What a value follows: fixed, the beat (a curve over some beats) or the sound (a band's level or its hits); hard or soft; the
 * two ends. A choice draws it again; an end that is dragged does not.
 */
export class AnimationEditor {
  readonly element = html`<div class="animation-editor"></div>`;
  readonly #edited: Edited;
  #animation: Animation | null;

  constructor(edited: Edited) {
    this.#edited = edited;
    this.#animation = edited.animation;
    this.#draw();
  }

  #draw(): void {
    const { param, value } = this.#edited;
    const animation = this.#animation;
    const setMode = (mode: Mode) => this.#choose(inMode(mode, this.#animation, param, value));
    this.element.replaceChildren(fragment`<h4>${param.label}</h4>${segmented(MODES, animation?.mode ?? "fixed", setMode)}${animation ? this.#choices(animation) : null}`);
  }

  #choices(animation: Animation): DocumentFragment {
    const jumps = steps(animation);
    return fragment`${animation.mode === "beat" ? this.#beatChoices(animation) : this.#soundChoices(animation)}
      ${jumps ? this.#row("change", [[false, "hard"], [true, "soft"]], animation.soft, (soft) => ({ ...animation, soft })) : null}
      ${hasEnds(animation) ? fragment`<h4>between</h4><div class="animation-editor__ends">${this.#end("from")}${this.#end("to")}</div>` : null}`;
  }

  #beatChoices(animation: BeatAnimation): DocumentFragment {
    return fragment`${this.#row("curve", curvesFor(this.#edited.param), animation.curve, (curve) => ({ ...animation, curve }))}
      ${this.#row("beats", BEATS, animation.beats, (beats) => ({ ...animation, beats }))}`;
  }

  #soundChoices(animation: SoundAnimation): DocumentFragment {
    return fragment`${this.#row("sound", BANDS, animation.band, (band) => ({ ...animation, band }))}
      ${this.#row("it moves", movesFor(this.#edited.param), animation.each, (each) => ({ ...animation, each }))}`;
  }

  /** A title and a row of buttons; `chosenAs`: the animation with that choice. */
  #row<T>(title: string, options: Options<T>, chosen: T, chosenAs: (value: T) => Animation): DocumentFragment {
    return fragment`<h4>${title}</h4>${segmented(options, chosen, (value) => this.#choose(withEndsOf(chosenAs(value), this.#animation)))}`;
  }

  #end(end: "from" | "to"): DocumentFragment {
    const now = this.#animation![end];
    return Array.isArray(now) ? this.#colorEnd(end, now) : this.#numberEnd(end, now);
  }

  #colorEnd(end: "from" | "to", color: readonly number[]): DocumentFragment {
    const picked = (event: Event) => this.#setEnd(end, fromHex((event.target as HTMLInputElement).value, color[3]));
    return fragment`<span>${end}</span><input class="animation-editor__color" type="color" value=${toHex(color)} oninput=${picked}>`;
  }

  #numberEnd(end: "from" | "to", value: number): DocumentFragment {
    const { param } = this.#edited;
    const label = html`<span>${end} ${formatValue(value)}</span>`;
    const input = numberInput(param.kind === "float" ? param : { min: null, max: null }, value, (value) => {
      label.textContent = `${end} ${formatValue(value)}`;
      this.#setEnd(end, value);
    });
    input.classList.add("animation-editor__number");
    return fragment`${label}${input}`;
  }

  #setEnd(end: "from" | "to", value: AnimationEnd): void {
    this.#animation = { ...this.#animation!, [end]: value };
    this.#edited.onChange(this.#animation);
  }

  #choose(animation: Animation | null): void {
    this.#animation = animation;
    this.#edited.onChange(animation);
    this.#draw();
    this.#edited.onDraw();
  }
}

/** (the ends may have been dragged since the row of buttons was drawn) */
function withEndsOf(animation: Animation, now: Animation | null): Animation {
  return now ? { ...animation, from: now.from, to: now.to } : animation;
}
