import type { Me } from "../../generated/index.ts";
import { dskIndex } from "../../core/arrangement/arrangement.ts";
import { costOn, type CostShown } from "../../core/costs/costs.ts";
import { sceneById } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";

/** What is on air and next: the buttons' colours, and each scene's cost. Many times a second: it sets classes and texts,
 *  and builds nothing. */
export function showTally(grid: HTMLElement, show: Show): void {
  const me = show.activeMe;
  for (const button of grid.querySelectorAll<HTMLElement>(".sel-button")) showSel(button, show, me);
  for (const button of grid.querySelectorAll<HTMLElement>(".scene-button")) {
    const { id, row } = button.dataset as { id: string; row: string };
    if (row === "pgm") button.classList.toggle("scene-button--on", id === me.program?.scene);
    else if (row === "pvw") {
      button.classList.toggle("scene-button--on", id === me.preview?.scene);
      button.classList.toggle("scene-button--mixing", me.transitionPosition != null);
    } else showDsk(button, me, dskIndex(row));
  }
}

function showSel(button: HTMLElement, { state }: Show, me: Me): void {
  const id = button.dataset.id!;
  button.classList.toggle("sel-button--on", id === state.show.selected);
  const cost = costOn(me, state.live.scenes[id]?.cost, sceneById(state, id)?.look.frameRateCap);
  showCost(button, cost ?? { share: 0, short: "", inWords: "" });
}

function showCost(button: HTMLElement, { share, short, inWords }: CostShown): void {
  const text = button.querySelector<HTMLElement>(".sel-button__cost")!;
  const bar = button.querySelector<HTMLElement>(".sel-button__share")!;
  text.textContent = short;
  text.title = inWords;
  bar.style.setProperty("--share", String(Math.min(1, share)));
  bar.classList.toggle("sel-button__share--warm", share > 0.4 && share <= 0.75);
  bar.classList.toggle("sel-button__share--hot", share > 0.75);
}

/** A DSK's current source: armed green, on air red, with two halves; disarmed and off air it is a plain button again. */
function showDsk(button: HTMLElement, me: Me, index: number): void {
  const dsk = me.dsks[index];
  const current = dsk?.source === button.dataset.id && (dsk.tie || dsk.onAir || dsk.level > 0);
  const onAir = current && dsk.level > 0;
  button.classList.toggle("scene-button--on", current);
  button.classList.toggle("scene-button--air", onAir);
  button.classList.toggle("scene-button--armed", current && dsk.tie);
  if (current) writeHalves(button, { armed: dsk.tie, onAir });
}

/** [secondary | primary]; armed: disarm it, fade it in now; on air: it goes with the take, fade it out now. */
function writeHalves(button: HTMLElement, { armed, onAir }: { armed: boolean; onAir: boolean }): void {
  const [secondary, primary] = button.querySelectorAll<HTMLElement>(".scene-button__half");
  write(secondary, armed ? "✕ disarm" : "off with take", armed ? "✕" : "take");
  write(primary, onAir ? "OFF" : "TO PGM", onAir ? "OFF" : "PGM");
}

/** `short`: for a narrow column. */
function write(half: HTMLElement, text: string, short: string): void {
  half.textContent = text;
  half.dataset.short = short;
}
