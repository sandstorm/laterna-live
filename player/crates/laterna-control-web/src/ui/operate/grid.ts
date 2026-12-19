// The grid: the bank's columns with the rows of the APC (the banks, SEL, DSK 1..n, PGM, PVW); what is on air colours it.
// Built again only when the arrangement changes (main.ts); the tally (many times a second) only sets classes and texts.
import { byId, html, classes } from "../common.ts";
import type { Command, Dsk, Me, Scene, UiState } from "../generated/index.ts";
import { currentState, onActiveMe, onDsk, send } from "./link.ts";
import { arrangement, nameOf, isDskRow, dskIndex, rowsOf, rowLabel, visible, type Row } from "./arrangement.ts";
import { lookById, lookOf } from "./looks.ts";
import { BANKS, columnsOf, banksOf, bankOf, showBank, bankName, type Bank } from "./banks.ts";
import { arranging } from "./view.ts";
import { selected, select } from "./strip.ts";
import { showCost } from "./health.ts";

/** A press on a scene's button (PVW, PGM, key) selects it: the SEL strip shows its controls, opening if closed. */
function selectPressed(id: string): void {
  if (selected !== id) select(id);
}

/** The top line of a scene's button: its number (keys 1-9), a note, its frame rate cap and resolution. */
function buttonTop(scene: Scene, row: Row, number: number | undefined): HTMLElement {
  const { frameRateCap: cap, renderScale: scale } = lookOf(scene);
  const shownNumber = number === undefined ? null : row === "pgm" ? `⌃${number}` : `${number}`;
  return html`<span class="num">
    ${shownNumber}
    ${scene.note ? html`<span class="note" title=${scene.note}></span>` : null}
    ${cap ? html`<span class="capb">${cap.fps}/s${cap.blend ? " ⇢" : ""}</span>` : null}
    ${scale ? html`<span class="capb">${scale.div === 2 ? "½" : "¼"}</span>` : null}
  </span>`;
}

/** DSK `dsk` of the active ME as the page shows it. */
function dskNow(dsk: number): Dsk | undefined {
  const state = currentState();
  return state.mes[state.activeMe]?.dsks[dsk];
}

/** DSK `dsk` armed with `scene`, or disarmed when it is armed with it already. */
function armDsk(dsk: number, scene: string): Command {
  const now = dskNow(dsk);
  return onDsk(dsk, { do: "arm", scene, armed: !(now?.tie && now.source === scene) });
}

/** A DSK row's two halves: [secondary | primary] (their texts come with the tally). */
function dskHalves(scene: Scene, row: Row): HTMLElement {
  const dsk = dskIndex(row);
  /** The left half: arms the DSK with this scene, or disarms it. */
  const arm = (ev: Event) => {
    ev.stopPropagation();
    send(armDsk(dsk, scene.id));
    selectPressed(scene.id);
  };
  /** The right half: fades the DSK in or out now. */
  const go = (ev: Event) => {
    ev.stopPropagation();
    send(onDsk(dsk, { do: "auto", onAir: !dskNow(dsk)?.onAir }));
    selectPressed(scene.id);
  };
  return html`<div class="halves"><span class="arm" onclick=${arm}></span><span class="go" onclick=${go}></span></div>`;
}

/** A scene's button on a row: PVW cues it, PGM takes it, a DSK row arms it. Its picture and name are on PVW, the name
 *  on the keys too; PGM, right above PVW, is plain. */
function sceneButton(scene: Scene, row: Row, number: number | undefined): HTMLElement {
  const thumb = scene.thumbnail && row === "pvw";
  /** Cues it (PVW), takes it (PGM) or arms it (a DSK row). */
  const press = () => {
    if (isDskRow(row)) send(armDsk(dskIndex(row), scene.id));
    else send(onActiveMe(row === "pgm" ? { do: "program", scene: scene.id } : { do: "cue", scene: scene.id }));
    selectPressed(scene.id);
  };
  return html`<button class=${classes("src", isDskRow(row) ? "key" : row, thumb && "thumb")} style=${thumb ? `background-image: url("${scene.thumbnail}");` : null}
      title=${nameOf(scene.id)} data-id=${scene.id} data-row=${row} onclick=${press}>
    ${buttonTop(scene, row, number)}
    ${row !== "pgm" ? html`<span class="label">${nameOf(scene.id)}</span>` : null}
    <span class="ms"></span>
    <div class="cost"><span></span></div>
    ${isDskRow(row) && !arranging ? dskHalves(scene, row) : null}
  </button>`;
}

/** The bank buttons (as many as there are columns, up to 8) above the grid. */
function bankButtons(me: Me, banks: Bank[], cols: number): HTMLElement[] {
  const shown = bankOf(me);
  return Array.from({ length: cols }, (_, k) => {
    if (k >= BANKS) return html`<div></div>`;
    const name = bankName(me, k, banks[k]);
    return html`<button class=${classes("bankb", k === shown && "on", !name && "none")} title=${name} onclick=${() => showBank(k)}>
      ${k + 1}${name ? html`<small>${name}</small>` : null}
    </button>`;
  });
}

/** The SEL buttons of the bank's columns. */
function selButtons(bank: Bank): HTMLElement[] {
  const scenes = currentState().scenes;
  return bank.map((i) => {
    if (i === null) return html`<div></div>`;
    const id = scenes[i].id;
    return html`<button class="selb" title=${nameOf(id)} data-sel=${id} onclick=${() => select(selected === id ? null : id)}>SEL</button>`;
  });
}

/** the visible PVW buttons of the bank, in order (keys 1-9) */
export let sceneOrder: number[] = [];

/** Builds the grid of ME `me`'s shown bank: the banks, SEL, DSK 1..n, PGM, PVW (the rows of the APC). */
export function buildGrid(me: Me): void {
  const shown = arrangement();
  const scenes = currentState().scenes;
  const rows = rowsOf(me);
  const banks = banksOf(me);
  const cols = columnsOf(me);
  const bank = banks[bankOf(me)];
  const scrolled = document.querySelector(".gridwrap")?.scrollLeft ?? 0;
  byId("strip").style.setProperty("--cols", String(cols));

  const tracks = ["34px", "5px", "42px"];
  const labels = [html`<div class="rl">BANK</div>`, html`<div class="rule"></div>`, html`<div class="rl sel">SEL</div>`];
  const cells = [...bankButtons(me, banks, cols), html`<div class="rule all"></div>`, ...selButtons(bank)];
  sceneOrder = bank.filter((i): i is number => i !== null && visible(shown, me, "pvw", scenes[i]));
  for (const row of rows) {
    // a gap between the DSK rows and PGM
    if (row === "pgm" && rows[0] !== "pgm") {
      for (let k = 0; k < cols; k++) cells.push(html`<div class="rowgap"></div>`);
      labels.push(html`<div class="rowgap"></div>`);
      tracks.push("4px");
    }
    labels.push(html`<div class="rl">${rowLabel(row)}</div>`);
    tracks.push(isDskRow(row) ? "48px" : "76px");
    for (const i of bank) {
      if (i === null || !visible(shown, me, row, scenes[i])) {
        cells.push(html`<div class="cell"><div class="empty"></div></div>`);
        continue;
      }
      const n = sceneOrder.indexOf(i) + 1;
      const numbered = !isDskRow(row) && n > 0 && n <= 9;
      cells.push(html`<div class="cell">${sceneButton(scenes[i], row, numbered ? n : undefined)}</div>`);
    }
  }

  const grid = html`<div class="grid" style=${{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`, minWidth: `${cols * 78 - 6}px`, gridTemplateRows: tracks.join(" ") }}>
    ${cells}
  </div>`;
  const wrap = html`<div class="gridwrap">${grid}</div>`;
  byId("labels").style.gridTemplateRows = tracks.join(" ");
  byId("labels").replaceChildren(...labels);
  swipeBetweenBanks(wrap);
  byId("grid").replaceChildren(wrap);
  wrap.scrollLeft = scrolled;
}

/** A swipe over the columns shows the next bank (where they all fit; else it scrolls). */
function swipeBetweenBanks(wrap: HTMLElement): void {
  let from: { x: number; y: number } | null = null;
  wrap.addEventListener(
    "touchstart",
    (ev) => {
      const touch = ev.touches[0];
      const allFit = wrap.scrollWidth <= wrap.clientWidth + 2;
      from = ev.touches.length === 1 && allFit ? { x: touch.clientX, y: touch.clientY } : null;
    },
    { passive: true },
  );
  wrap.addEventListener("touchend", (ev) => {
    if (!from) return;
    const touch = ev.changedTouches[0];
    const dx = touch.clientX - from.x;
    const dy = touch.clientY - from.y;
    from = null;
    if (Math.abs(dx) < 80 || Math.abs(dx) < 2 * Math.abs(dy)) return;
    ev.preventDefault(); // no press of the button it began on
    const state = currentState();
    showBank(bankOf(state.mes[state.activeMe]) + (dx < 0 ? 1 : -1));
  });
}

/** A DSK row's button: the DSK's current source (armed or on air: yellow, two halves); disarmed and off air it is a
 *  plain button again. */
function dskTally(button: HTMLElement, me: Me, row: Row, id: string): void {
  const dsk = me.dsks[dskIndex(row)];
  const current = dsk?.source === id && (dsk.tie || dsk.onAir || dsk.level > 0);
  const onAir = current && dsk.level > 0;
  button.classList.toggle("on", current);
  button.classList.toggle("air", onAir);
  button.classList.toggle("armed", current && dsk.tie);
  const halves = button.querySelector(".halves");
  if (!halves || !current) return;
  // [secondary | primary]: armed: disarm | fade in now (TO PGM); on air: off with the take | fade out now (OFF)
  const [secondary, primary] = halves.children as unknown as [HTMLElement, HTMLElement];
  secondary.textContent = dsk.tie ? "✕ disarm" : "off with take";
  primary.textContent = onAir ? "OFF" : "TO PGM";
  secondary.dataset.short = dsk.tie ? "✕" : "take";
  primary.dataset.short = onAir ? "OFF" : "PGM";
}

/** What is on air and next: the buttons' colours, and each scene's cost. */
export function tally(state: UiState, me: Me): void {
  const mixing = me.transitionPosition != null;
  const sceneOf = new Map(state.scenes.map((scene) => [scene.id, scene]));
  const periodMs = me.timing?.periodMs ?? 1000 / 50;

  for (const button of byId("grid").querySelectorAll<HTMLElement>(".src")) {
    const row = button.dataset.row!;
    const id = button.dataset.id!;
    showCost(button, sceneOf.get(id), periodMs, lookById(id).frameRateCap);
    if (row === "pgm") button.classList.toggle("on", id === me.program?.scene);
    else if (row === "pvw") {
      button.classList.toggle("on", id === me.preview?.scene);
      button.classList.toggle("mixing", mixing);
    } else dskTally(button, me, row, id);
  }
}
