import type { Me, Scene, UiState } from "../../generated/index.ts";
import { columnsInOrder, isDskRow, isVisible, rowLabel, rowsOf, saveArrangement } from "../../core/arrangement/arrangement.ts";
import { banksOf, columnCount, groupsIn, sceneIdsInBanks, setVisible, showBank, type Bank } from "../../core/banks/banks.ts";
import { nameOf, selectedScene, selectScene } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import { classes, html, morphChildren } from "../../hosts/dom/dom.ts";
import { nameField, segmented, type Choices } from "../../hosts/widgets/widgets.ts";
import { COLUMN_COUNTS, scenesBeyond, withBankName, withColumns, withSlots } from "./model/arrange-edits.ts";
import { placed, type Move, type Place } from "./model/slots.ts";
import { freeTile, sceneTile } from "./tile.ts";
import { TileDrag } from "./tile-drag.ts";
import "./arrange-view.css";

/** The APC has this many columns. */
const APC_COLUMNS = 8;

/**
 * All banks of the active ME at once, and below them all scenes. A scene is dragged into a place, out of one to the scenes
 * below, or tapped and then a free place tapped. Drawn whole and morphed into the page: the tiles stay where they are (no
 * flashing pictures), and so do the scroll positions.
 */
export class ArrangeView {
  readonly element = html`<div class="arrange"></div>`;
  readonly #show: Show;
  readonly #reset: () => HTMLElement;
  readonly #dragEnded: () => void;
  #drag: TileDrag | null = null;

  /** `reset`: builds the RESET button. `dragEnded`: the tiles were moved about, it has to be drawn again. */
  constructor(show: Show, { reset, dragEnded }: { reset: () => HTMLElement; dragEnded: () => void }) {
    this.#show = show;
    this.#reset = reset;
    this.#dragEnded = dragEnded;
  }

  /** A tile is in hand, or a bank's name is being typed: it must not be drawn now. */
  get isBusy(): boolean {
    return this.#drag !== null || (this.element.contains(document.activeElement) && document.activeElement instanceof HTMLInputElement);
  }

  draw(): void {
    const { state, activeMe } = this.#show;
    const banks = banksOf(state, activeMe);
    morphChildren(this.element, [this.#tools(activeMe), ...banks.map((bank, n) => this.#bankRow(activeMe, bank, n)), this.#gallery(activeMe, new Set(banks.flat()))]);
  }

  /** The line above the banks: the ME, the number of columns and what they hide; the rows of the selected scene. */
  #tools(me: Me): HTMLElement {
    const { state } = this.#show;
    const columns: Choices<number> = COLUMN_COUNTS.map((count) => [count, `${count}`]);
    const selected = selectedScene(state);
    return html`<div class="arrange__tools">
      <span>banks of <b class="arrange__me">${me.name}</b></span>
      <span>columns</span>
      ${segmented(columns, columnCount(state, me), (count) => saveArrangement(this.#show, withColumns(this.#show.state, me, count)))}
      <span>${columnsNote(state, me)}</span>
      ${selected ? html`<div class="arrange__rows"><b class="arrange__selected">${nameOf(state, selected.id)}</b>${this.#rowButtons(me, selected)}</div>` : null}
    </div>`;
  }

  /** The rows of the ME a scene can have a button on, to switch them. */
  #rowButtons(me: Me, scene: Scene): HTMLElement[] {
    return ["pvw", ...rowsOf(me).filter(isDskRow)].map((row) => {
      const isOn = isVisible(this.#show.state.show.arrangement, me, row, scene);
      const toggle = () => setVisible(this.#show, me, { row, scene, visible: !isOn });
      return html`<button class=${classes("arrange__row-button", isOn && "arrange__row-button--on")} onclick=${toggle}>${row === "pvw" ? "PGM / PVW" : rowLabel(row)}</button>`;
    });
  }

  /** A bank: a button that shows it, its name, its places. */
  #bankRow(me: Me, bank: Bank, n: number): HTMLElement {
    const { state } = this.#show;
    const name = state.show.arrangement.banks[me.name]?.names?.[n] ?? "";
    const rename = (next: string) => saveArrangement(this.#show, withBankName(this.#show.state, me, n, next));
    const places = bank.map((scene, column) => this.#place(me, scene, { bank: n, column }, column === APC_COLUMNS - 1 && bank.length > APC_COLUMNS));
    return html`<div class="bank-row" style=${{ gridTemplateColumns: `34px minmax(90px, 1.4fr) repeat(${bank.length}, minmax(0, 1fr))` }}>
      <button class=${classes("bank-row__show", n === me.bank && "bank-row__show--shown")} title="show this bank" onclick=${() => showBank(this.#show, n)}>${n + 1}</button>
      ${nameField(name, groupsIn(state, bank) || "name", rename)}
      ${places}
    </div>`;
  }

  #place(me: Me, index: number | null, at: Place, isApcEnd: boolean): HTMLElement {
    const look = isApcEnd && "apc-end";
    if (index !== null) return this.#tile(me, this.#show.state.show.scenes[index], { at, look });
    return freeTile(at, look, () => {
      const id = this.#show.state.show.selected;
      if (id) this.#put(me, { id, from: null, to: at });
    });
  }

  #tile(me: Me, scene: Scene, { at, look }: { at: Place | null; look: "apc-end" | "in-banks" | false }): HTMLElement {
    return sceneTile(this.#show, { me, scene, at, look, grab: (event) => this.#grab(event, me, scene.id, at) });
  }

  /** All scenes, group by group (those in a bank dimmed), and RESET. */
  #gallery(me: Me, inBanks: ReadonlySet<number | null>): HTMLElement {
    const { state } = this.#show;
    const stock = state.show.groups.flatMap((group, g) => {
      const scenes = columnsInOrder(state, g);
      if (!scenes.length) return [];
      const tiles = scenes.map((i) => this.#tile(me, state.show.scenes[i], { at: null, look: inBanks.has(i) && "in-banks" }));
      return [html`<h5 class="arrange__group">${group.name}</h5>`, ...tiles];
    });
    return html`<div class="arrange__gallery"><div class="arrange__stock">${stock}</div>${this.#reset()}</div>`;
  }

  #grab(event: PointerEvent, me: Me, id: string, from: Place | null): void {
    // (a second finger, or another mouse button)
    if (this.#drag || event.button !== 0) return;
    this.#drag = new TileDrag(event, {
      screen: this.element,
      stock: this.element.querySelector<HTMLElement>(".arrange__stock")!,
      slots: sceneIdsInBanks(this.#show.state, me),
      id,
      from,
      tapped: () => selectScene(this.#show, id),
      dropped: (move) => this.#put(me, move),
      ended: () => {
        this.#drag = null;
        this.#dragEnded();
      },
    });
  }

  /** (where there is no place for it, nothing changes) */
  #put(me: Me, move: Move): void {
    const { state } = this.#show;
    const slots = placed(sceneIdsInBanks(state, me), move);
    if (slots) saveArrangement(this.#show, withSlots(state, me, slots));
  }
}

/** What the number of columns hides, or that the APC has fewer. */
function columnsNote(state: UiState, me: Me): string {
  const beyond = scenesBeyond(state, me);
  if (beyond) return `${beyond} ${beyond === 1 ? "patch" : "patches"} further right not shown: more columns bring them back`;
  return columnCount(state, me) > APC_COLUMNS ? `the APC has the first ${APC_COLUMNS} (up to the light line)` : "";
}
