// The scenes a clip can show: tiles to drag into a track, and the list that + and a double click on an empty place open.
import { byId, html, morphChildren } from "../../common.ts";
import type { Clip, Scene, Timeline, TrackTarget } from "../../generated/index.ts";
import { currentState, redraw } from "../link.ts";
import { columns, nameOf } from "../arrangement.ts";
import { lookOf } from "../looks.ts";
import { closeFlyout, openFlyout } from "../flyout.ts";
import { ui } from "../ui.ts";
import { change, editable, timeline } from "./content.ts";
import { clipAt, clipsOn, freshId, withClip } from "./model.ts";
import { dragScene, selectClip } from "./tracks.ts";

/** how long a new clip is (seconds) */
const NEW_SECONDS = 8;

/** The scenes in the grid's order, without timelines (one cannot be a clip). */
function scenes(): Scene[] {
  return columns()
    .map((i) => currentState().scenes[i])
    .filter((scene) => scene.kind !== "timeline");
}

/** The timeline with the scene's presets if it had none of it (a copy: they are its own from then on), and a clip of the
 *  scene that follows `preset` (none given: the first there is). */
function newClip(now: Timeline, scene: Scene, id: number, preset?: number): { timeline: Timeline; clip: Clip } {
  const known = now.presets[scene.id];
  const slots = known ?? scene.controls.presets ?? {};
  const first = Object.keys(slots).map(Number).sort((a, b) => a - b)[0];
  const slot = preset ?? first;
  const next = known || first === undefined ? now : { ...now, presets: { ...now.presets, [scene.id]: slots } };
  const clip: Clip = { id, start: 0, length: NEW_SECONDS, scene: scene.id, fade: 0, ...(slot !== undefined && { preset: slot }) };
  return { timeline: next, clip };
}

let builtFrom = "";
export function renderLibrary(): void {
  const list = scenes();
  const from = JSON.stringify([editable(), list.map((scene) => [scene.id, scene.thumbnail, lookOf(scene).name])]);
  if (from === builtFrom) return;
  builtFrom = from;
  morphChildren(byId("tllib"), list.map(tile));
}

function tile(scene: Scene): HTMLElement {
  const picture = scene.thumbnail ? `background-image: url("${scene.thumbnail}");` : null;
  const press = (ev: PointerEvent) => {
    if (ev.button !== 0 || !editable()) return;
    const name = nameOf(scene.id);
    const now = currentState().scenes.find((other) => other.id === scene.id) ?? scene;
    const says = () => (byId("hint").textContent = `drag ${name} into a track`);
    dragScene(ev, (before, id) => newClip(before, now, id), html`<div class="tile scene-library__ghost" style=${picture}><span>${name}</span></div>`, says);
  };
  return html`<div class="tile scene-library__scene" style=${picture} title=${`${nameOf(scene.id)}: drag it into a track`} onpointerdown=${press}><span>${nameOf(scene.id)}</span></div>`;
}

/** Opens the list of scenes and their presets at `anchor`; the one chosen comes into `target` at `time` (`x`: where the
 *  pointer is). */
export function addScene(anchor: HTMLElement, target: TrackTarget, time: number, x?: number): void {
  const now = timeline();
  const panel = byId("flytimeline");
  if (!now) return;
  const choose = (scene: Scene, preset?: number) => {
    closeFlyout();
    change((before) => {
      const id = freshId(before);
      const made = newClip(before, scene, id, preset);
      selectClip(id);
      // an empty place is filled up to the next clip; over another one it takes its full length
      const free = clipAt(before, target, time) ? Infinity : Math.min(Infinity, ...clipsOn(before, target).filter((clip) => clip.start > time).map((clip) => clip.start - time));
      return withClip(made.timeline, target, { ...made.clip, start: Math.max(0, time), length: Math.min(NEW_SECONDS, free) });
    });
  };
  const wanted = scenes().filter((scene) => (lookOf(scene).role === "key") === (target.dsk !== undefined));
  const rows = [...wanted, ...scenes().filter((scene) => !wanted.includes(scene))].map((scene) => {
    const slots = Object.keys(now.presets[scene.id] ?? scene.controls.presets ?? {}).map(Number);
    const picture = scene.thumbnail ? `background-image: url("${scene.thumbnail}");` : null;
    return html`<div class="add-scene">
      <button class="tile add-scene__scene" style=${picture} onclick=${() => choose(scene)}><span>${nameOf(scene.id)}</span></button>
      ${slots.map((slot) => html`<button class="add-scene__preset" onclick=${() => choose(scene, slot)} aria-label=${`${nameOf(scene.id)} preset ${slot}`}>${slot}</button>`)}
    </div>`;
  });
  panel.replaceChildren(html`<h4>Scene, and its presets</h4>`, ...rows);
  if (openFlyout(panel, anchor) && x !== undefined) panel.style.left = `${Math.max(8, Math.min(innerWidth - panel.offsetWidth - 8, x))}px`;
}

/** Opens the panel for a new timeline: its name, and the group its folder goes into. */
export function newTimeline(anchor: HTMLElement, make: (group: string, name: string) => void): void {
  const { groups, scenes: all, timelines } = currentState();
  const usual = all.find((scene) => scene.id === (ui.timeline ?? timelines[0]?.scene))?.group ?? 0;
  const name = html<HTMLInputElement>`<input class="nm new-timeline__name" type="text" maxlength="60" placeholder="name" enterkeyhint="done">`;
  const group = html<HTMLSelectElement>`<select class="new-timeline__groups">${groups.map((one, i) => html`<option value=${one.name} selected=${i === usual}>${one.name}</option>`)}</select>`;
  const create = () => {
    if (!name.value.trim()) return name.focus();
    closeFlyout();
    make(group.value, name.value.trim());
    redraw();
  };
  name.onkeydown = (ev) => {
    ev.stopPropagation();
    if (ev.key === "Enter") create();
  };
  const panel = byId("flytimeline");
  panel.replaceChildren(html`<h4>New timeline</h4>`, html`<div class="new-timeline">${name}<label class="new-timeline__group">in the group ${group}</label><button class="new-timeline__create" onclick=${create}>Create</button></div>`);
  if (openFlyout(panel, anchor)) name.focus();
}
