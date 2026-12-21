import { Disposable } from "../../core/disposable/disposable.ts";
import type { Show } from "../../core/show/show.ts";
import type { SceneFolder, ShowSetup } from "../../generated/index.ts";
import { confirmInterruption } from "../../hosts/dialog/dialog.ts";
import { html, morphChildren } from "../../hosts/dom/dom.ts";
import { count, openInterruption } from "./model/interruptions.ts";
import type { ShowSetupModel } from "./model/show-setup-model.ts";
import { tablet } from "./tablet.ts";
import "./show-setup.css";

/** Scenes that can be added, the show's files, another show, and a tablet: each with its name at the left. */
export class ShowSetupView {
  readonly #model: ShowSetupModel;
  readonly #show: Show;
  readonly #rows = html`<div></div>`;
  readonly element = html`<div class="show-setup">${this.#rows}</div>`;
  /** How a tablet gets here: also while the show is locked. */
  readonly tablet = html`<div class="show-setup" data-always-open></div>`;
  readonly #subscription: Disposable;
  /** Called before the switcher starts again with another show. */
  readonly #leaving: () => void;

  constructor(model: ShowSetupModel, show: Show, leaving: () => void) {
    this.#model = model;
    this.#show = show;
    this.#leaving = leaving;
    this.#subscription = model.onDidChange(() => this.#draw());
  }

  /** No question stays over the page. */
  closeDialogs(): void {
    for (const dialog of this.element.querySelectorAll("dialog")) dialog.close();
  }

  dispose(): void {
    this.closeDialogs();
    this.#subscription.dispose();
  }

  #draw(): void {
    const { setup, message } = this.#model;
    const said = html`<div class="show-setup__message" role="status">${message}</div>`;
    if (!setup) return morphChildren(this.#rows, said);
    morphChildren(this.#rows, [
      ...(setup.note ? [html`<p class="show-setup__note">${setup.note}</p>`] : []),
      ...(setup.configFile && setup.unused.length ? [row("New scenes", this.#unused(setup))] : []),
      row("Files", files(setup)),
      row("Another show", this.#shows(setup)),
      said,
    ]);
    morphChildren(this.tablet, row("Pair a tablet", [tablet(setup)]));
  }

  /** The folders with scenes that lie beside the show's own but are not in it. */
  #unused({ unused }: ShowSetup): HTMLElement[] {
    const add = ({ name, folder }: SceneFolder) => void this.#model.editGroups({ do: "add", name, folder });
    return unused.map((folder) => html`<div class="show-setup__line" id=${`folder-${folder.folder}`}>
      <div><b>${folder.name}</b><div class="show-setup__path">${folder.folder}/ · ${count(folder.scenes, "scene")}</div></div>
      <button class="show-setup__button" disabled=${this.#model.isBusy} onclick=${() => add(folder)}>add</button>
    </div>`);
  }

  #shows({ shows }: ShowSetup): HTMLElement[] {
    const button = (label: string, act: () => void) => html`<button class="show-setup__button" disabled=${this.#model.isBusy} onclick=${act}>${label}</button>`;
    const line = ({ name, folder }: { name: string; folder: string }) => html`<div class="show-setup__line" id=${`show-${folder}`}>
      <div><b>${name}</b><div class="show-setup__path">${folder}</div></div>${button("open…", () => void this.#open(folder))}
    </div>`;
    const openTyped = () => {
      const { value } = this.element.querySelector<HTMLInputElement>(".show-setup__folder")!;
      if (value.trim()) void this.#open(value);
    };
    const onEnter = (event: KeyboardEvent) => {
      if (event.key === "Enter") openTyped();
    };
    const field = html`<div class="show-setup__line" id="typed-show">
      <input class="field show-setup__folder" placeholder="or its folder: ~/shows/party" aria-label="folder of another show" autocapitalize="off" autocorrect="off" spellcheck="false" onkeydown=${onEnter}>${button("open…", openTyped)}
    </div>`;
    return [...shows.map(line), field];
  }

  /** The show there is checked, then asked about, then opened. */
  async #open(folder: string): Promise<void> {
    const found = await this.#model.find(folder);
    if (!found || !(await confirmInterruption(this.element, openInterruption(this.#show.state, this.#model.setup!.name, found)))) return;
    if (await this.#model.open(found)) this.#leaving();
  }
}

function row(label: string, content: HTMLElement[]): HTMLElement {
  return html`<section class="show-setup__row"><h3 class="show-setup__label">${label}</h3><div>${content}</div></section>`;
}

function files({ folder, configFile, stateFile, logFile }: ShowSetup): HTMLElement[] {
  const list: [what: string, path: string | null][] = [
    ["Show", folder],
    ["MEs, outputs, folders", configFile],
    ["Looks, presets, order", stateFile],
    ["Log", logFile],
  ];
  return [html`<dl class="show-setup__files">${list.map(([what, path]) => (path ? html`<div class="show-setup__file"><dt>${what}</dt><dd class="show-setup__path">${path}</dd></div>` : null))}</dl>`];
}
