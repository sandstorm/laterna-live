import { html } from "../../../hosts/dom/dom.ts";
import { onPress } from "../../../hosts/widgets/widgets.ts";
import type { Player } from "../editor/player.ts";
import "./transport.css";

/** How long the lock is held to open it (ms; as long as it fills, transport.css). */
const HOLD_MS = 800;

/** Play / Stop, fade out, to the start, the position, and the lock of the timeline `scene`; `sync` shows how it is now. */
export function transport(player: Player, scene: string): { element: HTMLElement; sync(): void } {
  const play = html`<button class="transport__button transport__button--play" aria-label="Play or stop" title="play / stop (Space)"></button>`;
  onPress(play, () => player.playOrStop(scene));
  const fade = html`<button class="transport__button" title="the music fades out, then it stops" onclick=${() => player.fadeOut(scene)}>fade out</button>` as HTMLButtonElement;
  const rewind = html`<button class="transport__button" title="to the start (Home)" onclick=${() => player.seek(scene, 0)}>⇤</button>`;
  const position = html`<b class="transport__position"></b>`;
  const lock = lockButton(player, scene);
  const sync = () => {
    const state = player.stateOf(scene);
    if (!state) return;
    play.classList.toggle("transport__button--playing", state.playing);
    fade.disabled = !state.playing;
    fade.classList.toggle("transport__button--fading", state.fadingOut);
    position.textContent = timeText(player.positionOf(scene));
    lock.hidden = !state.onAir;
    lock.classList.toggle("transport__button--unlocked", !state.locked);
    lock.textContent = state.locked ? "ON AIR, locked: hold to edit" : "ON AIR: edits show at once. Lock";
  };
  sync();
  return { element: html`<div class="transport">${play}${fade}${rewind}${position}${lock}</div>`, sync };
}

/** Minutes, seconds and tenths. */
export function timeText(seconds: number): string {
  const tenths = Math.floor(seconds * 10 + 0.01);
  return `${Math.floor(tenths / 600)}:${((tenths % 600) / 10).toFixed(1).padStart(4, "0")}`;
}

/** Locks with a tap; held, it opens: edits are on air at once then. */
function lockButton(player: Player, scene: string): HTMLElement {
  let holding: ReturnType<typeof setTimeout> | undefined;
  const letGo = () => {
    clearTimeout(holding);
    button.classList.remove("transport__button--holding");
  };
  const open = () => {
    letGo();
    player.lock(scene, false);
  };
  const press = () => {
    if (!player.stateOf(scene)?.locked) return player.lock(scene, true);
    button.classList.add("transport__button--holding");
    holding = setTimeout(open, HOLD_MS);
  };
  const noMenu = (event: Event) => event.preventDefault();
  const button = html`<button class="transport__button transport__button--lock" onpointerdown=${press} onpointerup=${letGo} onpointerleave=${letGo} onpointercancel=${letGo} oncontextmenu=${noMenu}></button>`;
  return button;
}
