// Dragging a scene's tile in arrange: into a place of a bank (the others make room, as on a phone's home screen), out
// of one to the scenes below, or a tap that selects it.
import { byId, html } from "../common.ts";
import type { Me, Scene } from "../generated/index.ts";
import { redraw } from "./link.ts";
import { slotIds } from "./banks.ts";
import { select } from "./selection.ts";
import { ui } from "./ui.ts";
import { type Place, placed, putScene } from "./slots.ts";

/** the scene being dragged */
export let drag: { id: string } | null = null;

/** a bank's place on the page as it was when the drag began (the tiles move about while one is dragged, the places
 *  do not) */
interface PlaceOnPage extends Place {
  tile: HTMLElement;
  rect: DOMRect;
}

/** Drags `scene`'s tile from `from` (null: the scenes below); a tap without moving selects it. */
export function dragTile(ev: PointerEvent, me: Me, scene: Scene, from: Place | null): void {
  ev.preventDefault();
  const dragged = ev.currentTarget as HTMLElement;
  const start = { x: ev.clientX, y: ev.clientY };
  const startRect = dragged.getBoundingClientRect();
  const box = byId("arrange");
  const stock = box.querySelector<HTMLElement>(".stock")!;
  const old = slotIds(me);
  const places: PlaceOnPage[] = [...box.querySelectorAll<HTMLElement>(".lrow .tile")].map((placeTile) => ({
    tile: placeTile,
    bank: Number(placeTile.dataset.l),
    column: Number(placeTile.dataset.k),
    rect: placeTile.getBoundingClientRect(),
  }));
  const placeAt = (p: Place) => places.find((place) => place.bank === p.bank && place.column === p.column)!;
  const scrollTop = box.scrollTop;
  const scrolled = () => box.scrollTop - scrollTop;
  let ghost: HTMLElement | null = null;
  let hole: HTMLElement | null = null;
  /** where a drop goes: a place, null (out, to the scenes below), undefined (nowhere: as it was) */
  let to: Place | null | undefined;
  drag = { id: scene.id };

  /** the place under the pointer, the scenes below, or nowhere */
  const target = (pointer: PointerEvent): Place | null | undefined => {
    const y = pointer.clientY + scrolled();
    const first = places[0].rect;
    const last = places.at(-1)!.rect;
    if (y >= first.top - 8 && y <= last.bottom + 4 && pointer.clientX >= first.left - 8 && pointer.clientX <= last.right + 8) {
      // the nearest place, rows counting thrice
      const distance = (place: PlaceOnPage) => Math.hypot(pointer.clientX - (place.rect.left + place.rect.right) / 2, 3 * (y - (place.rect.top + place.rect.bottom) / 2));
      const nearest = places.reduce((best, place) => (distance(place) < distance(best) ? place : best));
      return { bank: nearest.bank, column: nearest.column };
    }
    const below = stock.getBoundingClientRect();
    const overStock = pointer.clientX >= below.left && pointer.clientX <= below.right && pointer.clientY >= below.top && pointer.clientY <= below.bottom;
    return from && overStock ? null : undefined;
  };

  /** Shows what a drop here would make of it: the hole where it goes, every other tile moved to its place. */
  const preview = () => {
    const now = to === undefined ? old : placed(old, scene.id, from, to);
    stock.classList.toggle("over", to === null);
    hole!.hidden = !to || !now;
    if (to) {
      const r = placeAt(to).rect;
      Object.assign(hole!.style, { left: r.left + "px", top: r.top - scrolled() + "px", width: r.width + "px", height: r.height + "px" });
    }
    // the places scenes have now (one may be in several banks: each to its nearest, the same place first)
    const free: { id: string; bank: number; column: number }[] = [];
    (now ?? old).forEach((bank, n) =>
      bank.forEach((id, column) => {
        const isTheDrop = to && now && n === to.bank && column === to.column;
        if (id !== null && !isTheDrop) free.push({ id, bank: n, column });
      }),
    );
    const takeNearest = (id: string, p: Place) => {
      const distance = (q: Place) => Math.abs(q.bank - p.bank) * 100 + Math.abs(q.column - p.column);
      const candidates = free.filter((q) => q.id === id).sort((a, b) => distance(a) - distance(b));
      if (!candidates.length) return null;
      free.splice(free.indexOf(candidates[0]), 1);
      return candidates[0];
    };
    for (const p of places) {
      const id = old[p.bank][p.column];
      if (id === null) continue;
      if (from && p.bank === from.bank && p.column === from.column) {
        p.tile.style.opacity = to === undefined ? "" : "0";
        continue;
      }
      const goesTo = takeNearest(id, p);
      const r = goesTo && placeAt(goesTo).rect;
      p.tile.style.transform = r ? `translate(${r.left - p.rect.left}px, ${r.top - p.rect.top}px)` : "";
    }
  };

  /** The tile follows the pointer (from 8 px on: less is a tap). */
  const move = (pointer: PointerEvent) => {
    if (!ghost) {
      if (Math.hypot(pointer.clientX - start.x, pointer.clientY - start.y) < 8) return;
      ghost = dragged.cloneNode(true) as HTMLElement;
      ghost.classList.add("ghost");
      ghost.style.width = startRect.width + "px";
      hole = html`<div class="hole" hidden></div>`;
      document.body.append(hole, ghost);
      document.body.classList.add("dragging");
    }
    ghost.style.left = pointer.clientX - (start.x - startRect.left) + "px";
    ghost.style.top = pointer.clientY - (start.y - startRect.top) + "px";
    const now = target(pointer);
    if (JSON.stringify(now) === JSON.stringify(to)) return;
    to = now;
    preview();
  };
  /** Let go: the scene goes where it was dropped; a tap selects it. */
  const end = (pointer: PointerEvent) => {
    document.removeEventListener("pointermove", move);
    document.removeEventListener("pointerup", end);
    document.removeEventListener("pointercancel", end);
    document.body.classList.remove("dragging");
    stock.classList.remove("over");
    drag = null;
    ui.viewFrom = ""; // the tiles were moved about: arrange is built again
    if (!ghost) {
      // a tap: selects it
      if (pointer.type === "pointerup") select(scene.id);
      else redraw();
      return;
    }
    ghost.remove();
    hole!.remove();
    if (pointer.type === "pointerup" && to !== undefined) putScene(me, scene.id, from, to);
    else redraw();
  };
  document.addEventListener("pointermove", move);
  document.addEventListener("pointerup", end);
  document.addEventListener("pointercancel", end);
}
