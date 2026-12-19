// The connection: a WebSocket (state pushed on change, commands sent on it); polling over HTTP while it is down.
import { byId, post } from "../common.ts";
import type { Command, DskCommand, MeCommand, Reply, SceneCommand, UiState } from "../generated/index.ts";

const page = document.documentElement.dataset;
/** which UI the show serves: a state from another one loads the page again */
const BUILD = page.build;
const WS_PORT = page.wsPort;

/** the show's state as last received (null before the first) */
export let state: UiState | null = null;
let draw: (state: UiState) => void = () => {};

/** The state as last received; the views run only once there is one. */
export function currentState(): UiState {
  if (!state) throw new Error("no state from the show yet");
  return state;
}

/** Draws every state that comes in with `render`, from now on. */
export function start(render: (state: UiState) => void): void {
  draw = render;
  poll();
  connect();
  setInterval(poll, 500);
}

/** Draws the last state again (after a change of the page's own). */
export function redraw(): void {
  if (state) draw(state);
}

/** A state from the show: drawn; one from a show with a newer page (built and started again meanwhile) loads it. */
function take(received: UiState): void {
  if (received.build && received.build !== BUILD) {
    location.reload();
    return;
  }
  state = received;
  draw(received);
}

/** Shows or hides "switcher not reachable". */
function showOffline(offline: boolean): void {
  byId("offline").style.display = offline ? "block" : "none";
}

let socket: WebSocket | null = null;
let socketFailures = 0;

/** The PIN the page was opened with (kept in a cookie). */
function cookiePin(): string {
  return document.cookie.match(/(?:^|; )cnpin=([^;]*)/)?.[1] ?? "";
}

/** Opens the socket, and again whenever it closes. */
function connect(): void {
  let opening: WebSocket;
  try {
    opening = new WebSocket(`ws://${location.hostname}:${WS_PORT}/?pin=${encodeURIComponent(cookiePin())}`);
  } catch {
    setTimeout(connect, 2000);
    return;
  }
  opening.onopen = () => {
    socket = opening;
    socketFailures = 0;
    showOffline(false);
  };
  opening.onmessage = (ev) => {
    const received = JSON.parse(ev.data) as UiState | Reply;
    if ("mes" in received) take(received);
    else if (received.error) byId("hint").textContent = received.error;
  };
  opening.onclose = () => {
    if (socket === opening) socket = null;
    // the show restarted (a new socket port): the page again
    if (++socketFailures >= 3) {
      fetch("/", { cache: "no-store" })
        .then((response) => {
          if (response.ok) location.reload();
        })
        .catch(() => {});
    }
    setTimeout(connect, 1000);
  };
}

/** Whether commands can go on the socket. */
function socketOpen(): boolean {
  return socket !== null && socket.readyState === WebSocket.OPEN;
}

/** Commands for the show, carried out in this order: on the socket; while it is down, over HTTP (and the state
 *  polled at once). */
export function send(...commands: Command[]): void {
  if (!commands.length) return;
  const body = commands.length === 1 ? commands[0] : commands;
  if (socketOpen()) socket!.send(JSON.stringify(body));
  else
    post("/api/command", body)
      .then(() => poll())
      .catch(() => {});
}

/** `command` for the ME the page acts on. */
export function onActiveMe(command: MeCommand): Command {
  return { me: currentState().activeMe, ...command };
}

/** `command` for DSK `dsk` (0..) of the ME the page acts on. */
export function onDsk(dsk: number, command: DskCommand): Command {
  return { me: currentState().activeMe, dsk, ...command };
}

/** `command` for scene `scene`'s controls. */
export function onScene(scene: string, command: SceneCommand): Command {
  return { scene, ...command };
}

let polling = false;
/** The state over HTTP, while the socket is down. */
async function poll(): Promise<void> {
  if (polling || socketOpen()) return;
  polling = true;
  try {
    const response = await fetch("/api/state", { cache: "no-store" });
    if (response.status === 403) location.reload();
    const received = (await response.json()) as UiState;
    showOffline(false);
    take(received);
  } catch {
    showOffline(true);
  }
  polling = false;
}
