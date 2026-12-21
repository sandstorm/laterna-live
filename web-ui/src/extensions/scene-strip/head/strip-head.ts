import type { Scene } from "../../../generated/index.ts";
import { sortedJson } from "../../../core/json/json.ts";
import { controlsOf, restartOf, sendToScene } from "../../../core/scenes/scenes.ts";
import type { Show } from "../../../core/show/show.ts";
import { html, morphChildren } from "../../../hosts/dom/dom.ts";
import { holdButton } from "../../../hosts/widgets/widgets.ts";
import { settingsLine, settingsPanel } from "./scene-settings.ts";
import "./strip-head.css";

const PRESET_SLOTS = 14;

/** Right of the faders: the scene's presets with 🎲 and reset, its settings (the ⚙ opens them), the way to the editor, and the
 *  controls that are no faders. */
export class StripHead {
  readonly #show: Show;
  readonly #presets = html`<div class="strip-head__presets"></div>`;
  readonly #line = html`<div class="strip-head__line"></div>`;
  readonly #panel = html`<div class="strip-head__panel"></div>`;
  // (data-desk-optional: the window does not leave room for them, they scroll)
  readonly #others = html`<div class="controls strip-head__others" data-desk-optional></div>`;
  // (data-desk-head: the window leaves room for it)
  readonly element = html`<div class="strip-head" data-desk-head>${this.#presets}${this.#line}${this.#panel}${this.#others}</div>`;
  #slots: HTMLElement[] = [];
  #scene = "";
  #builtFrom = "";
  #settingsOpen = false;

  constructor(show: Show) {
    this.#show = show;
  }

  draw(scene: Scene): void {
    const { state } = this.#show;
    if (scene.id !== this.#scene) {
      this.#scene = scene.id;
      this.#buildPresets(scene.id);
    }
    const me = this.#show.activeMe;
    const from = sortedJson([scene.id, scene.name, scene.kind, scene.look, scene.edit, restartOf(scene), state.show.groups[scene.group], state.show.arrangement, me.name, me.dsks.length, this.#settingsOpen]);
    if (from !== this.#builtFrom) {
      this.#builtFrom = from;
      this.#build(scene);
    }
    const { presets } = controlsOf(state, scene.id);
    this.#slots.forEach((slot, k) => slot.classList.toggle("hold-button--full", !!presets?.[k + 1]));
  }

  /** The scene's controls that are no faders. */
  showOthers(controls: readonly HTMLElement[]): void {
    this.#others.replaceChildren(...controls);
  }

  #build(scene: Scene): void {
    const toggle = () => {
      this.#settingsOpen = !this.#settingsOpen;
      this.draw(scene);
    };
    const edit = scene.edit ? [html`<a class="strip-head__edit" href=${scene.edit} target="_blank">edit ↗</a>`] : [];
    morphChildren(this.#line, [settingsLine({ scene, group: this.#show.state.show.groups[scene.group] }, this.#settingsOpen, toggle), ...edit]);
    morphChildren(this.#panel, this.#settingsOpen ? [settingsPanel(this.#show, scene)] : []);
  }

  /** As the APC's two lowest rows: 7 presets and 🎲, 7 presets and reset. */
  #buildPresets(id: string): void {
    const send = (what: Parameters<typeof sendToScene>[2]) => sendToScene(this.#show, id, what);
    this.#slots = Array.from({ length: PRESET_SLOTS }, (_, k) =>
      holdButton(String(k + 1), { tap: () => send({ do: "recallPreset", slot: k + 1 }), hold: () => send({ do: "storePreset", slot: k + 1 }) }),
    );
    const randomize = html`<button class="strip-head__randomize" title="new floats, colours and points within their ranges" onclick=${() => send({ do: "randomize" })}>🎲</button>`;
    const reset = html`<button class="strip-head__reset" title="the patch's own values, nothing follows the beat" onclick=${() => send({ do: "reset" })}>reset</button>`;
    this.#presets.replaceChildren(...this.#slots.slice(0, 7), randomize, ...this.#slots.slice(7), reset);
  }
}
