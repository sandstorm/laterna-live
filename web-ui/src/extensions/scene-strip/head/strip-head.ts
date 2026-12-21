import type { Scene } from "../../../generated/index.ts";
import { costInWords } from "../../../core/costs/costs.ts";
import { sortedJson } from "../../../core/json/json.ts";
import { controlsOf, nameOf, restartOf, sendToScene } from "../../../core/scenes/scenes.ts";
import type { Show } from "../../../core/show/show.ts";
import { fragment, html, morphChildren } from "../../../hosts/dom/dom.ts";
import { holdButton } from "../../../hosts/widgets/widgets.ts";
import { settingsLine, settingsPanel } from "./scene-settings.ts";
import "./strip-head.css";

const PRESET_SLOTS = 14;

/**
 * The strip's head: the scene's name and kind, its settings (the ⚙ opens them), what it costs; its presets with 🎲 and
 * reset; and the way to the editor.
 */
export class StripHead {
  readonly #show: Show;
  readonly #line = html`<div class="strip-head__line"></div>`;
  readonly #cost = html`<div class="strip-head__cost"></div>`;
  readonly #presets = html`<div class="strip-head__presets"></div>`;
  readonly #more = html`<div class="strip-head__more"></div>`;
  // (data-desk-head: the window leaves room for it over the faders)
  readonly element = html`<div class="strip-head" data-desk-head>
    <div class="strip-head__name">${this.#line}${this.#cost}</div>${this.#presets}${this.#more}
  </div>`;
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
    this.#cost.textContent = this.#cost.title = costInWords(state.live.scenes[scene.id]?.cost);
    const { presets } = controlsOf(state, scene.id);
    this.#slots.forEach((slot, k) => slot.classList.toggle("hold-button--full", !!presets?.[k + 1]));
  }

  #build(scene: Scene): void {
    const toggle = () => {
      this.#settingsOpen = !this.#settingsOpen;
      this.draw(scene);
    };
    const name = html`<b class="strip-head__title">${nameOf(this.#show.state, scene.id)}</b>`;
    morphChildren(this.#line, [name, html`<span class="strip-head__kind">${scene.kind}</span>`, settingsLine({ scene, group: this.#show.state.show.groups[scene.group] }, this.#settingsOpen, toggle)]);
    const edit = scene.edit ? html`<a class="strip-head__edit" href=${scene.edit} target="_blank">edit ↗</a>` : null;
    morphChildren(this.#more, fragment`${edit}${this.#settingsOpen ? settingsPanel(this.#show, scene) : null}`);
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
