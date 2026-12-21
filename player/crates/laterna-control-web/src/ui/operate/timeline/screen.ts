// The screen "Timelines": which one is open, what drives it, the scenes, the selected clip, the tracks.
import { byId, classes, html, morphChildren } from "../../common.ts";
import type { MeCommand, UiState } from "../../generated/index.ts";
import { currentState, redraw, send } from "../link.ts";
import { nameOf } from "../arrangement.ts";
import { closeFlyout } from "../flyout.ts";
import { keep, ui } from "../ui.ts";
import { canRedo, canUndo, change, editable, follow, openTimeline, redo, timeline, undo } from "./content.ts";
import { renderClipStrip } from "./clip-strip.ts";
import { newTimeline, renderLibrary } from "./library.ts";
import { clipAt, findClip, split, withoutClip } from "./model.ts";
import { movePlayhead, renderTracks, startTracks, targets, zoom } from "./tracks.ts";
import { command, playOrStop, positionOf, transport, type Transport } from "./transport.ts";

/** the timeline just made here: opened once the show has it */
let awaited: { group: string; name: string } | null = null;

function open(scene: string): void {
  ui.timeline = scene;
  ui.clip = null;
  keep("cn-timeline", scene);
  redraw();
}

/** The one to show: the one opened last, else the first there is. */
function choose(state: UiState): void {
  const made = awaited && state.scenes.find((scene) => scene.kind === "timeline" && scene.name === awaited!.name && state.groups[scene.group]?.name === awaited!.group);
  if (made && state.timelines.some((timeline) => timeline.scene === made.id)) {
    awaited = null;
    ui.timeline = made.id;
    ui.clip = null;
    keep("cn-timeline", made.id);
  }
  if (!state.timelines.some((timeline) => timeline.scene === ui.timeline)) ui.timeline = state.timelines[0]?.scene ?? null;
}

/** On the preview or the program of the MEs it has clips for (the show puts it on all of them). */
function show(how: "cue" | "program"): void {
  const state = currentState();
  const scene = ui.timeline;
  if (!scene) return;
  const plays = (me: string) => timeline()?.tracks.some((track) => track.target.me === me && track.clips.length);
  const active = state.mes[state.activeMe];
  const me = active && plays(active.name) ? state.activeMe : Math.max(0, state.mes.findIndex((other) => plays(other.name)));
  const what: MeCommand = { do: how, scene };
  send({ me, ...what });
}

function splitAtPlayhead(): void {
  const at = positionOf(ui.timeline!);
  change((now) => {
    const selected = findClip(now, ui.clip);
    const under = selected ? [selected.clip] : targets().flatMap((target) => clipAt(now, target, at) ?? []);
    return under.reduce((next, clip) => split(next, clip.id, at), now);
  });
}

function removeSelected(): void {
  const id = ui.clip;
  if (id === null || !editable()) return;
  ui.clip = null;
  change((now) => withoutClip(now, id));
}

let driven: { scene: string; transport: Transport } | null = null;

function renderBar(state: UiState): void {
  const scene = ui.timeline;
  const bar = byId("tlbar");
  if (!scene) {
    driven = null;
    bar.hidden = true;
    return;
  }
  bar.hidden = false;
  if (driven?.scene !== scene) {
    driven = { scene, transport: transport(scene) };
    const button = (id: string, text: string, title: string, act: () => void) => html`<button class="timeline-bar__button" id=${id} title=${title} onclick=${act}>${text}</button>`;
    bar.replaceChildren(
      driven.transport,
      html`<div class="timeline-bar__buses">${button("tlpvw", "PVW", "on the preview of its MEs, to see it in the multiview", () => show("cue"))}${button("tlpgm", "PGM", "on the outputs, at once", () => show("program"))}</div>`,
      html`<span class="timeline-bar__gap"></span>`,
      button("tlsnaps", "Snap", "edges attract (N)", toggleSnap),
      button("tlsplit", "Split", "the clip in two at the playhead (S)", splitAtPlayhead),
      button("tldelete", "Delete", "the selected clip (Delete)", removeSelected),
      button("tlundo", "Undo", "Cmd Z", undo),
      button("tlredo", "Redo", "Shift Cmd Z", redo),
      button("tlout", "−", "a longer stretch in view", () => zoom(ui.pixelsPerSecond / 1.5)),
      button("tlin", "+", "a shorter stretch in view", () => zoom(ui.pixelsPerSecond * 1.5)),
      button("tlall", "Fit", "all of it in view", () => zoom(0)),
    );
  }
  driven.transport.sync();
  const can = editable();
  const button = (id: string) => byId<HTMLButtonElement>(id);
  button("tlpvw").classList.toggle("timeline-bar__button--cued", state.mes.some((me) => me.preview?.scene === scene));
  button("tlpgm").classList.toggle("timeline-bar__button--live", state.mes.some((me) => me.program?.scene === scene));
  button("tlsnaps").classList.toggle("timeline-bar__button--on", ui.snaps);
  button("tlsplit").disabled = !can;
  button("tldelete").disabled = !can || !timeline() || !findClip(timeline()!, ui.clip);
  button("tlundo").disabled = !can || !canUndo();
  button("tlredo").disabled = !can || !canRedo();
}

function toggleSnap(): void {
  ui.snaps = !ui.snaps;
  redraw();
}

function renderList(state: UiState): void {
  const create = (ev: Event) =>
    newTimeline(ev.currentTarget as HTMLElement, (group, name) => {
      awaited = { group, name };
      send({ do: "newTimeline", group, name });
      setTimeout(() => {
        if (awaited?.name !== name) return;
        awaited = null;
        // (the show says why in its log)
        byId("hint").textContent = currentState().log.findLast((line) => line.includes("new timeline")) ?? `${name}: not made`;
      }, 3000);
    });
  const tabs = state.timelines.map((timeline) => html`<button class=${classes("timeline-list__tab", timeline.scene === ui.timeline && "timeline-list__tab--open", timeline.onAir && "timeline-list__tab--live")} onclick=${() => open(timeline.scene)}>${nameOf(timeline.scene)}</button>`);
  const says = state.timelines.length ? null : html`<p class="dim timeline-list__explanation">A timeline plays scenes at set times, on one ME or on several together. It is a scene itself: cue and take it like any other.</p>`;
  morphChildren(byId("tllist"), [...tabs, html`<button id="tlnew" class="timeline-list__new opens" onclick=${create}>New timeline</button>`, ...(says ? [says] : [])]);
}

let listFrom = "";
/** Draws the screen (only while it is shown). */
export function renderTimelines(state: UiState): void {
  choose(state);
  const from = JSON.stringify([ui.timeline, state.timelines.map(({ scene, onAir }) => [scene, onAir, nameOf(scene)])]);
  if (from !== listFrom) {
    listFrom = from;
    renderList(state);
  }
  follow();
  renderBar(state);
  const error = openTimeline()?.error;
  byId("tlerror").textContent = error ? `Its file cannot be read, so it cannot be changed here: ${error}` : "";
  for (const id of ["tllib", "tlstrip", "tltracks"]) byId(id).hidden = !ui.timeline;
  if (!ui.timeline) return;
  renderLibrary();
  renderClipStrip();
  renderTracks();
}

/** A key on this screen. */
export function timelineKey(ev: KeyboardEvent): void {
  const scene = ui.timeline;
  const key = ev.key.toLowerCase();
  if (!scene || ev.altKey) return;
  const seek = (at: number) => command(scene, { do: "seek", at: Math.max(0, at) });
  const act: Record<string, () => void> = {
    " ": () => playOrStop(scene),
    n: toggleSnap,
    s: splitAtPlayhead,
    delete: removeSelected,
    backspace: removeSelected,
    home: () => seek(0),
    arrowleft: () => seek(Math.ceil(positionOf(scene) - 0.02) - 1),
    arrowright: () => seek(Math.floor(positionOf(scene) + 0.02) + 1),
    escape: () => {
      if (ui.flyoutButton) return closeFlyout();
      ui.clip = null;
      redraw();
    },
  };
  const withModifier = ev.metaKey || ev.ctrlKey;
  const wanted = withModifier ? (key === "z" ? (ev.shiftKey ? redo : undo) : undefined) : act[key];
  if (!wanted || (ev.repeat && !key.startsWith("arrow") && key !== "z")) return;
  ev.preventDefault();
  wanted();
}

startTracks(redraw);
/** The time goes on between two states. */
function tick(): void {
  if (ui.screen === "timelines" && openTimelineIfAny()?.playing) {
    movePlayhead();
    driven?.transport.sync();
  }
  requestAnimationFrame(tick);
}
/** (before the first state there is none) */
function openTimelineIfAny() {
  try {
    return openTimeline();
  } catch {
    return undefined;
  }
}
requestAnimationFrame(tick);
