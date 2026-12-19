// The board: MEs with their feeds at the left, outputs at the right, wires between; the show's frame rate above.
import { byId, html, svg, morphChildren } from "../common.ts";
import type { SetupRoute } from "../generated/index.ts";
import { setup, info, send, oldWire, takeStatus } from "./state.ts";
import { changes, title } from "./words.ts";
import { meCard, outputCard } from "./cards.ts";
import { addButtons } from "./add.ts";
import { openMeSettings } from "./me.ts";

const FRAME_RATES = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];

/** The show's frame rate menu: the usual rates and the show's own. Reads `setup.frameRate`. */
function frameRateOptions(): HTMLOptionElement[] {
  const now = setup.frameRate.draft;
  const rates = FRAME_RATES.includes(now) ? [...FRAME_RATES] : [...FRAME_RATES, now];
  rates.sort((a, b) => a - b);
  return rates.map((f) => html<HTMLOptionElement>`<option value=${f} selected=${f === now}>${f} fps</option>`);
}

/** A wire from an ME's feed to an output: a curve and a dot at the output. `old`: where it was before the last
 *  change (grey, dashed). */
function wire(feed: Element, output: HTMLElement, route: SetupRoute, old: boolean, board: DOMRect): SVGElement[] {
  const from = feed.getBoundingClientRect();
  const to = output.getBoundingClientRect();
  const color = old ? "#777" : getComputedStyle(output).getPropertyValue("--mec");
  const x1 = from.right - board.left;
  const y1 = from.top + from.height / 2 - board.top;
  const x2 = to.left - board.left;
  const y2 = to.top + 24 - board.top;
  const dx = Math.max(40, (x2 - x1) / 2);
  const selected = setup.selected === Number(output.dataset.i);
  const width = old ? "2" : selected ? "4" : "2.5";
  const dashes = old ? "3 5" : route.ftb ? null : "6 5";
  const curve = svg`<path d=${`M${x1},${y1} C${x1 + dx},${y1} ${x2 - dx},${y2} ${x2},${y2}`} fill="none" stroke=${color}
    stroke-width=${width} opacity=${old ? "0.6" : null} stroke-dasharray=${dashes} />`;
  const dot = svg`<circle cx=${x2} cy=${y2} r="4" fill=${color} />`;
  return [curve, dot];
}

/** The wires between feeds and outputs, from where the cards are now; the old ones (undo goes back to) under the
 *  others. */
export function drawWires(): void {
  const board = byId("board").getBoundingClientRect();
  const wires: [HTMLElement, SetupRoute, boolean][] = [];
  for (const output of document.querySelectorAll<HTMLElement>(".out")) {
    const route = setup.draft[Number(output.dataset.i)];
    const was = oldWire(route);
    if (was) wires.unshift([output, was, true]);
    if (route.open) wires.push([output, route, false]);
  }
  const drawn: SVGElement[] = [];
  for (const [output, route, old] of wires) {
    const feed = document.querySelector(`.feed[data-me="${CSS.escape(route.me)}"][data-feed="${route.feed}"]`);
    if (feed) drawn.push(...wire(feed, output, route, old, board));
  }
  byId("wires").replaceChildren(...drawn);
}

/** The line under the board: what to do next, what was said, or what the last change was. */
function message(): string {
  const said = takeStatus();
  if (setup.selected !== null) return `now tap the feed for ${title(setup.draft[setup.selected])[1]}`;
  if (said) return said;
  const last = setup.undo.at(-1);
  if (last) return last.what;
  if (info().saves) return "every change is live at once and saved in show.json";
  return "every change is live at once (no show.json: until the switcher quits)";
}

/** Draws Setup from its state (morphed into the page: an open menu stays open); sends a change the draft has. */
export function render(): void {
  if (!setup.info) return;
  morphChildren(byId("frameRate"), frameRateOptions());
  const addMe = info().show ? html`<button id="addme" onclick=${() => openMeSettings(null)}>+ ME</button>` : null;
  morphChildren(byId("mes"), [...info().mes.map(meCard), ...(addMe ? [addMe] : [])]);
  morphChildren(byId("outs"), outputOrder().map((i) => outputCard(setup.draft[i], i)));
  morphChildren(byId("add"), addButtons());
  if (!setup.sending && changes().length) send();
  const undo = byId<HTMLButtonElement>("undo");
  undo.disabled = setup.undo.length === 0;
  undo.textContent = setup.undo.length > 1 ? `undo (${setup.undo.length})` : "undo";
  byId("msg").textContent = message();
  requestAnimationFrame(drawWires);
}

/** The outputs' order on the board: per ME its window first, then the rest as listed (indexes into the draft). */
function outputOrder(): number[] {
  const draft = setup.draft;
  const windowFirst = (a: number, b: number) => (draft[b].window ? 1 : 0) - (draft[a].window ? 1 : 0) || a - b;
  return draft.map((_, i) => i).sort(windowFirst);
}
