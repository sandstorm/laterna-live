// The tracks: per ME its keys and its background, clips on them, the time above. A clip is dragged, trimmed at its ends,
// faded in at its dot; its neighbours give way at once, here and on the outputs that show the timeline.
import { byId, classes, html } from "../../common.ts";
import type { Clip, Scene, Timeline, TrackTarget } from "../../generated/index.ts";
import { currentState } from "../link.ts";
import { nameOf } from "../arrangement.ts";
import { ui } from "../ui.ts";
import { begin, contentVersion, during, editable, end, openTimeline, timeline } from "./content.ts";
import { clipsOn, endOf, endOfAll, findClip, freshId, sameTarget, SHORTEST, startingAt, withClip } from "./model.ts";
import { command, positionOf, timeText } from "./transport.ts";
import { addScene } from "./library.ts";

/** an edge this close (px) attracts */
const SNAPS_PX = 9;
/** a pointer that moved less (px) is a click */
const CLICK_PX = 4;
const LONGEST_VIEW = 400;

const scroller = (): HTMLElement => byId("tlscroll");
const song = (): HTMLElement => byId("tlsong");
const px = (seconds: number): string => `${(seconds * ui.pixelsPerSecond).toFixed(1)}px`;

/** The tracks shown: for each ME its keys, then its background; then what the timeline has for MEs the show lacks. */
export function targets(): TrackTarget[] {
  const known = currentState().mes.flatMap((me): TrackTarget[] => [...(me.dsks ?? []).map((_, dsk) => ({ me: me.name, dsk })), { me: me.name }]);
  const others = (timeline()?.tracks ?? []).filter((track) => track.clips.length && !known.some((target) => sameTarget(target, track.target)));
  return [...known, ...others.map((track) => track.target)];
}

export function targetName(target: TrackTarget): string {
  return target.dsk === undefined ? target.me : `${target.me} KEY ${target.dsk + 1}`;
}

/** How long the tracks are (seconds): room after the last clip. */
const length = (now: Timeline): number => Math.max(60, endOfAll(now) + 30);

function clipBox(clip: Clip, scenes: Map<string, Scene>): HTMLElement {
  const scene = scenes.get(clip.scene);
  const own = Object.keys(clip.values ?? {}).length > 0;
  const moments = [...new Set(Object.values(clip.keyframes ?? {}).flatMap((keyframes) => keyframes.map((keyframe) => keyframe.at.toFixed(2))))].map(Number);
  const picture = scene?.thumbnail ? { backgroundImage: `url("${scene.thumbnail}")` } : {};
  const label = `${nameOf(clip.scene)}${clip.preset ? ` ${clip.preset}` : ""}${own ? " *" : ""}`;
  return html`<div class=${classes("clip", clip.id === ui.clip && "clip--selected", !scene && "clip--missing", !editable() && "clip--locked")} data-clip=${clip.id} title=${scene ? label : `${clip.scene}: not in the show`} style=${{ left: px(clip.start), width: px(clip.length), ...picture }}>
    ${clip.fade > 0 ? html`<i class="clip__fade" style=${{ width: px(clip.fade) }}></i>` : null}
    <b class="clip__name">${label}</b>
    ${moments.filter((at) => at >= -0.01 && at <= clip.length + 0.01).map((at) => html`<i class="clip__keyframe" style=${{ left: px(at) }}></i>`)}
    <i class="clip__edge clip__edge--start" data-edge="start"></i><i class="clip__edge clip__edge--end" data-edge="end"></i>
    <i class="clip__fade-handle" data-edge="fade" style=${{ left: px(clip.fade) }}></i>
  </div>`;
}

function ruler(seconds: number): HTMLElement {
  const every = [1, 2, 5, 10, 20, 30, 60].find((n) => n * ui.pixelsPerSecond >= 56) ?? 120;
  const marks = Array.from({ length: Math.ceil(seconds / every) }, (_, i) => html`<span class="tracks__time" style=${{ left: px(i * every) }}>${timeText(i * every).replace(/\.0$/, "")}</span>`);
  return html`<div class="tracks__ruler">${marks}</div>`;
}

let builtFrom = "";
/** Draws the tracks if something in them changed, and the playhead. */
export function renderTracks(): void {
  const now = timeline();
  const shown = targets();
  const scenes = currentState().scenes;
  const from = JSON.stringify([ui.timeline, contentVersion(), ui.clip, ui.pixelsPerSecond, shown, editable(), scenes.map((scene) => scene.thumbnail)]);
  if (from !== builtFrom) {
    builtFrom = from;
    const byScene = new Map(scenes.map((scene) => [scene.id, scene]));
    byId("tlheads").replaceChildren(html`<div class="tracks__ruler"></div>`, ...shown.map(head));
    const lanes = shown.map((target, i) => html`<div class=${classes("tracks__lane", target.dsk !== undefined && "tracks__lane--key")} data-lane=${i}>${now ? clipsOn(now, target).map((clip) => clipBox(clip, byScene)) : null}</div>`);
    const seconds = now ? length(now) : 60;
    song().style.width = px(seconds);
    song().replaceChildren(ruler(seconds), ...lanes, html`<div class="tracks__snap" id="tlsnap" hidden></div>`, html`<div class="tracks__playhead" id="tlhead"></div>`);
  }
  movePlayhead();
}

function head(target: TrackTarget): HTMLElement {
  const add = html<HTMLButtonElement>`<button class="tracks__add" title="a scene at the playhead" aria-label=${`add to ${targetName(target)}`} disabled=${!editable()} onclick=${() => addScene(add, target, positionOf(ui.timeline!))}>+</button>`;
  return html`<div class=${classes("tracks__head", target.dsk !== undefined && "tracks__head--key")}><span class="tracks__name">${targetName(target)}</span>${add}</div>`;
}

/** The playhead where the timeline is; while it plays the tracks scroll along. */
export function movePlayhead(): void {
  const line = document.getElementById("tlhead");
  const state = openTimeline();
  if (!line || !state) return;
  const at = positionOf(state.scene) * ui.pixelsPerSecond;
  line.style.transform = `translateX(${at.toFixed(1)}px)`;
  if (!state.playing || dragging) return;
  const { scrollLeft, clientWidth } = scroller();
  if (at < scrollLeft || at > scrollLeft + clientWidth * 0.85) scroller().scrollLeft = at - clientWidth * 0.15;
}

/** Another scale, the moment at `x` (px in the window of the tracks) stays there; 0: all of it. */
export function zoom(to: number, x = scroller().clientWidth / 2): void {
  const now = timeline();
  const box = scroller();
  const at = (box.scrollLeft + x) / ui.pixelsPerSecond;
  const all = (box.clientWidth || 900) / (now ? length(now) : 60);
  ui.pixelsPerSecond = Math.min(LONGEST_VIEW, Math.max(all, to));
  renderTracks();
  box.scrollLeft = at * ui.pixelsPerSecond - x;
}

// ---- snapping

/** `time` at an edge, the playhead or a whole second if one is near; `not`: the clip that moves. */
function snapped(now: Timeline, time: number, not: number): { time: number; hit: boolean } {
  if (!ui.snaps) return { time: Math.max(0, time), hit: false };
  const reach = SNAPS_PX / ui.pixelsPerSecond;
  const clips = now.tracks.flatMap((track) => track.clips).filter((clip) => clip.id !== not);
  const edges = [0, positionOf(ui.timeline!), ...clips.flatMap((clip) => [clip.start, endOf(clip)])];
  if (ui.pixelsPerSecond >= 14) edges.push(Math.round(time));
  const nearest = edges.reduce((best, edge) => (Math.abs(edge - time) < Math.abs(best - time) ? edge : best), Infinity);
  return Math.abs(nearest - time) <= reach ? { time: nearest, hit: true } : { time: Math.max(0, time), hit: false };
}

function showSnap(time: number | null): void {
  const line = document.getElementById("tlsnap");
  if (!line) return;
  line.hidden = time === null;
  if (time !== null) line.style.transform = `translateX(${px(time)})`;
}

/** Where a clip of `seconds` goes that is held at `start`: its start or its end is attracted, whichever is nearer. */
function placed(now: Timeline, start: number, seconds: number, not: number): { start: number; line: number | null } {
  const a = snapped(now, start, not);
  const b = snapped(now, start + seconds, not);
  const byEnd = b.hit && b.time >= seconds && (!a.hit || Math.abs(b.time - seconds - start) < Math.abs(a.time - start));
  if (byEnd) return { start: b.time - seconds, line: b.time };
  return { start: a.time, line: a.hit ? a.time : null };
}

// ---- dragging

let dragging = false;
const timeAt = (ev: MouseEvent): number => (ev.clientX - song().getBoundingClientRect().left) / ui.pixelsPerSecond;

/** The track under the pointer. */
function targetAt(ev: MouseEvent): TrackTarget | undefined {
  const lane = [...song().querySelectorAll<HTMLElement>(".tracks__lane")].find((box) => {
    const at = box.getBoundingClientRect();
    return ev.clientY >= at.top && ev.clientY < at.bottom;
  });
  return lane && targets()[Number(lane.dataset.lane)];
}

/** Follows the pointer from `down` until it is let go: `move` once it is a drag, `done` with whether it was one and whether
 *  it ended well. */
export function follow(down: PointerEvent, move: (ev: PointerEvent) => void, done: (moved: boolean, kept: boolean) => void): void {
  let moved = false;
  const onMove = (ev: PointerEvent) => {
    if (ev.pointerId !== down.pointerId) return;
    if (!moved) {
      if (Math.hypot(ev.clientX - down.clientX, ev.clientY - down.clientY) < CLICK_PX) return;
      moved = dragging = true;
      // (what was pressed is drawn anew meanwhile: the finger must not lose the drag)
      byId("timelines").setPointerCapture(ev.pointerId);
    }
    // at the edge the tracks scroll along
    const box = scroller().getBoundingClientRect();
    if (ev.clientX > box.right - 28) scroller().scrollLeft += 14;
    else if (ev.clientX > box.left && ev.clientX < box.left + 28) scroller().scrollLeft -= 14;
    move(ev);
  };
  const onEnd = (ev: PointerEvent) => {
    if (ev.pointerId !== down.pointerId) return;
    for (const [type, listener] of listeners) removeEventListener(type, listener);
    dragging = false;
    showSnap(null);
    done(moved, ev.type === "pointerup");
  };
  const listeners = [
    ["pointermove", onMove],
    ["pointerup", onEnd],
    ["pointercancel", onEnd],
  ] as const;
  for (const [type, listener] of listeners) addEventListener(type, listener);
}

/** Selects the clip `id` (null: none). */
export function selectClip(id: number | null): void {
  ui.clip = id;
}

function dragClip(down: PointerEvent, id: number, edge: string | undefined, redraw: () => void): void {
  const from = timeAt(down);
  const wasSelected = ui.clip === id;
  // a finger moves only what is selected, else it scrolls
  if (down.pointerType === "touch" && !wasSelected) return;
  if (!wasSelected) {
    selectClip(id);
    redraw();
  }
  const change = (ev: PointerEvent) => {
    const now = begin();
    const found = now && findClip(now, id);
    if (!now || !found) return;
    const by = timeAt(ev) - from;
    const { clip } = found;
    let { target } = found;
    let next = clip;
    let line: number | null = null;
    if (edge === "fade") next = { ...clip, fade: Math.min(clip.length, Math.max(0, clip.fade + by)) };
    else if (edge === "start") {
      const to = snapped(now, clip.start + by, id);
      line = to.hit ? to.time : null;
      next = startingAt(clip, Math.min(to.time, endOf(clip) - SHORTEST));
    } else if (edge === "end") {
      const to = snapped(now, endOf(clip) + by, id);
      line = to.hit ? to.time : null;
      const seconds = Math.max(SHORTEST, to.time - clip.start);
      next = { ...clip, length: seconds, fade: Math.min(clip.fade, seconds) };
    } else {
      const to = placed(now, clip.start + by, clip.length, id);
      line = to.line;
      next = { ...clip, start: to.start };
      target = targetAt(ev) ?? target;
    }
    during(withClip(now, target, next));
    showSnap(line);
  };
  follow(down, change, (moved, kept) => {
    if (moved) end(kept);
  });
}

/** Drags a scene from the library into a track: it is there, and the others give way, as long as it is over one. */
export function dragScene(down: PointerEvent, make: (now: Timeline, id: number) => { timeline: Timeline; clip: Clip } | null, ghost: HTMLElement, clicked: () => void): void {
  let id: number | null = null;
  let over = false;
  const move = (ev: PointerEvent) => {
    const now = begin();
    if (!now) return;
    id ??= freshId(now);
    if (!ghost.isConnected) document.body.append(ghost);
    ghost.style.left = `${ev.clientX + 10}px`;
    ghost.style.top = `${ev.clientY + 8}px`;
    const box = scroller().getBoundingClientRect();
    const target = ev.clientX >= box.left && ev.clientX <= box.right ? targetAt(ev) : undefined;
    const made = target && make(now, id);
    over = !!made;
    ghost.hidden = over;
    if (!target || !made) {
      during(now);
      return showSnap(null);
    }
    const to = placed(now, timeAt(ev), made.clip.length, id);
    selectClip(id);
    during(withClip(made.timeline, target, { ...made.clip, start: to.start }));
    showSnap(to.line);
  };
  follow(down, move, (moved, kept) => {
    ghost.remove();
    if (!moved) return clicked();
    if (!over || !kept) selectClip(null);
    end(over && kept);
  });
}

/** Sets the tracks up, once: what pressing them does. */
export function startTracks(redraw: () => void): void {
  const seek = (ev: MouseEvent) => {
    if (ui.timeline) command(ui.timeline, { do: "seek", at: Math.max(0, timeAt(ev)) });
  };
  song().addEventListener("pointerdown", (ev) => {
    if (ev.button !== 0) return;
    const pressed = ev.target as HTMLElement;
    if (pressed.closest(".tracks__ruler")) {
      seek(ev);
      return follow(ev, seek, () => {});
    }
    const clip = pressed.closest<HTMLElement>(".clip");
    if (clip) dragClip(ev, Number(clip.dataset.clip), pressed.dataset.edge, redraw);
  });
  song().addEventListener("click", (ev) => {
    const pressed = ev.target as HTMLElement;
    const clip = pressed.closest<HTMLElement>(".clip");
    const id = clip ? Number(clip.dataset.clip) : null;
    if (pressed.closest(".tracks__ruler") || id === ui.clip) return;
    selectClip(id);
    redraw();
  });
  song().addEventListener("dblclick", (ev) => {
    const pressed = ev.target as HTMLElement;
    const lane = pressed.closest<HTMLElement>(".tracks__lane");
    const target = targetAt(ev);
    if (lane && target && !pressed.closest(".clip") && editable()) addScene(lane, target, timeAt(ev), ev.clientX);
  });
  const box = scroller();
  const wheel = (ev: WheelEvent) => {
    if (!ev.ctrlKey && !ev.metaKey) return;
    ev.preventDefault();
    zoom(ui.pixelsPerSecond * Math.exp(-ev.deltaY * 0.01), ev.clientX - box.getBoundingClientRect().left);
  };
  box.addEventListener("wheel", wheel, { passive: false });
  let pinch: { apart: number; scale: number } | null = null;
  const apart = ([a, b]: TouchList) => Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
  box.addEventListener("touchstart", (ev) => (pinch = ev.touches.length === 2 ? { apart: apart(ev.touches), scale: ui.pixelsPerSecond } : null), { passive: true });
  const pinched = (ev: TouchEvent) => {
    if (!pinch || ev.touches.length !== 2) return;
    ev.preventDefault();
    const middle = (ev.touches[0].clientX + ev.touches[1].clientX) / 2;
    zoom((pinch.scale * apart(ev.touches)) / pinch.apart, middle - box.getBoundingClientRect().left);
  };
  box.addEventListener("touchmove", pinched, { passive: false });
}
