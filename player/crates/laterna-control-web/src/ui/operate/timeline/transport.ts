// Where a timeline is, and what drives it: Play, Stop, a position; the lock while it is on air (pressed and held to open).
import { html } from "../../common.ts";
import type { TimelineCommand, TimelineState } from "../../generated/index.ts";
import { currentState, send } from "../link.ts";
import { onPress } from "../widgets.ts";

/** how long the lock is held to open it (ms) */
const HOLD_MS = 800;

export function command(scene: string, what: TimelineCommand): void {
  send({ timeline: scene, ...what });
}

/** where each timeline was, and when that was said */
const said = new Map<string, { state: TimelineState; at: number }>();

/** Where the timeline is now: it goes on between two states. */
export function positionOf(scene: string): number {
  const state = currentState().timelines.find((timeline) => timeline.scene === scene);
  if (!state) return 0;
  let last = said.get(scene);
  if (last?.state !== state) said.set(scene, (last = { state, at: performance.now() }));
  // (no states for a while: the connection is down)
  const since = Math.min(1, (performance.now() - last.at) / 1000);
  return state.position + (state.playing ? since : 0);
}

export function timeText(seconds: number): string {
  const tenths = Math.floor(seconds * 10 + 0.01);
  return `${Math.floor(tenths / 600)}:${((tenths % 600) / 10).toFixed(1).padStart(4, "0")}`;
}

export function playOrStop(scene: string): void {
  const state = currentState().timelines.find((timeline) => timeline.scene === scene);
  if (state) command(scene, { do: state.playing ? "stop" : "play" });
}

export type Transport = HTMLElement & { sync(): void };

/** Play / Stop, to the start, the position, and the lock, for the timeline `scene`; `sync` shows how it is now. */
export function transport(scene: string): Transport {
  const play = html<HTMLButtonElement>`<button class="transport__button transport__button--play" aria-label="Play or stop" title="play / stop (Space)"></button>`;
  onPress(play, () => playOrStop(scene));
  const rewind = html`<button class="transport__button" title="to the start (Home)" onclick=${() => command(scene, { do: "seek", at: 0 })}>⇤</button>`;
  const position = html`<b class="transport__position"></b>`;
  const lock = html<HTMLButtonElement>`<button class="transport__button transport__button--lock"></button>`;
  let holding: ReturnType<typeof setTimeout> | undefined;
  const letGo = () => {
    clearTimeout(holding);
    lock.classList.remove("transport__button--holding");
  };
  const locked = () => !!currentState().timelines.find((timeline) => timeline.scene === scene)?.locked;
  lock.addEventListener("pointerdown", () => {
    if (!locked()) return command(scene, { do: "lock", locked: true });
    lock.classList.add("transport__button--holding");
    holding = setTimeout(() => {
      letGo();
      command(scene, { do: "lock", locked: false });
    }, HOLD_MS);
  });
  for (const over of ["pointerup", "pointerleave", "pointercancel"]) lock.addEventListener(over, letGo);
  lock.oncontextmenu = (ev) => ev.preventDefault();
  const box = html`<div class="transport">${play}${rewind}${position}${lock}</div>`;
  const sync = () => {
    const state = currentState().timelines.find((timeline) => timeline.scene === scene);
    if (!state) return;
    play.classList.toggle("transport__button--playing", state.playing);
    position.textContent = timeText(positionOf(scene));
    lock.hidden = !state.onAir;
    lock.classList.toggle("transport__button--unlocked", !state.locked);
    lock.textContent = state.locked ? "ON AIR, locked: hold to edit" : "ON AIR: edits show at once. Lock";
  };
  return Object.assign(box, { sync });
}
