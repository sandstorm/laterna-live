import type { Me } from "../../generated/index.ts";
import { isDskRow, isVisible, rowLabel, rowsOf } from "../../core/arrangement/arrangement.ts";
import { BANKS, bankName, banksOf, columnCount, showBank, type Bank } from "../../core/banks/banks.ts";
import type { Show } from "../../core/show/show.ts";
import { classes, html, morphChildren } from "../../hosts/dom/dom.ts";
import { BankScroller } from "./bank-scroller.ts";
import { bankTally } from "./model/bank-tally.ts";
import { sceneButton, selButton } from "./scene-button.ts";
import "./grid.css";

/** The rows' heights (`--rows`: as the operator made them, times these). */
const DSK_ROW = "calc(48px * var(--rows, 1))";
const SCENE_ROW = "calc(76px * var(--rows, 1))";
const GAP_ROW = "4px";

/** The grid's elements: the bank row, and under it every bank side by side. Built again it is morphed into the page: a
 *  swipe, and the button under a finger, stay. */
export class GridView {
  readonly #show: Show;
  readonly #labels = html`<div class="grid__labels"></div>`;
  readonly #head = html`<div class="grid__columns grid__head"></div>`;
  readonly #pages = html`<div class="grid__pages"></div>`;
  readonly element = html`<div class="grid">${this.#labels}<div class="grid__banks">${this.#head}${this.#pages}</div></div>`;
  readonly banks: BankScroller;

  constructor(show: Show) {
    this.#show = show;
    this.banks = new BankScroller(this.#pages, this.#head, show);
  }

  build(): void {
    const { state, activeMe } = this.#show;
    const banks = banksOf(state, activeMe);
    const count = columnCount(state, activeMe);
    document.documentElement.style.setProperty("--columns", String(count));
    const columns = { gridTemplateColumns: `repeat(${count}, minmax(0, 1fr))` };
    const heights = ["42px", ...lines(activeMe).map((line) => (line === null ? GAP_ROW : isDskRow(line) ? DSK_ROW : SCENE_ROW))].join(" ");

    this.#labels.style.gridTemplateRows = `34px 5px ${heights}`;
    morphChildren(this.#labels, labels(activeMe));
    Object.assign(this.#head.style, columns);
    morphChildren(this.#head, [...this.#bankButtons(activeMe, banks, count), html`<div class="grid__rule grid__rule--all"></div>`]);
    morphChildren(this.#pages, banks.map((bank) => html`<div class="grid__columns grid__page" style=${{ ...columns, gridTemplateRows: heights }}>${this.#cells(activeMe, bank)}</div>`));
  }

  /** As many bank buttons as there are columns. */
  #bankButtons(me: Me, banks: Bank[], count: number): HTMLElement[] {
    return Array.from({ length: count }, (_, k) => {
      if (k >= BANKS) return html`<div></div>`;
      const name = bankName(this.#show.state, me, k, banks[k]);
      // (small dots in the corner, set by `showBankTally`: a scene of the bank on program, on preview)
      const dots = html`<span class="bank-button__tally"><span class="bank-button__dot bank-button__dot--program" hidden></span><span class="bank-button__dot bank-button__dot--preview" hidden></span></span>`;
      return html`<button class=${classes("bank-button", !name && "bank-button--empty")} title=${name} onclick=${() => showBank(this.#show, k)}>
        ${k + 1}${name ? html`<small class="bank-button__name">${name}</small>` : null}${dots}
      </button>`;
    });
  }

  /** The banks' dots as the ME is now: after every change, without building the buttons again. */
  showBankTally(): void {
    const me = this.#show.activeMe;
    const { scenes } = this.#show.state.show;
    const banks = banksOf(this.#show.state, me);
    this.#head.querySelectorAll(".bank-button").forEach((button, k) => {
      const tally = bankTally(me, (banks[k] ?? []).map((i) => (i === null ? null : (scenes[i]?.id ?? null))));
      const [program, preview] = button.querySelectorAll<HTMLElement>(".bank-button__dot");
      if (program) program.hidden = !tally.program;
      if (preview) preview.hidden = !tally.preview;
    });
  }

  /** A bank's cells: SEL, DSK 1..n, a gap, PGM, PVW. */
  #cells(me: Me, bank: Bank): HTMLElement[] {
    const { arrangement, scenes } = this.#show.state.show;
    const cells = bank.map((i) => (i === null ? html`<div></div>` : selButton(this.#show, scenes[i])));
    for (const row of lines(me)) {
      for (const i of bank) {
        if (row === null) cells.push(html`<div></div>`);
        else if (i === null || !isVisible(arrangement, me, row, scenes[i])) cells.push(html`<div class="grid__cell"><div class="grid__empty"></div></div>`);
        else cells.push(html`<div class="grid__cell">${sceneButton(this.#show, { scene: scenes[i], row })}</div>`);
      }
    }
    return cells;
  }
}

/** The rows with the gap (null) between the DSKs and PGM. */
function lines(me: Me): (string | null)[] {
  return rowsOf(me).flatMap((row) => (row === "pgm" && me.dsks.length ? [null, row] : [row]));
}

function labels(me: Me): HTMLElement[] {
  // (data-stretches: the window measures them to make the rows higher or lower)
  const rows = lines(me).map((row) => (row === null ? html`<div></div>` : html`<div class="grid__label" data-stretches>${rowLabel(row)}</div>`));
  return [html`<div class="grid__label">BANK</div>`, html`<div class="grid__rule"></div>`, html`<div class="grid__label grid__label--sel">SEL</div>`, ...rows];
}
