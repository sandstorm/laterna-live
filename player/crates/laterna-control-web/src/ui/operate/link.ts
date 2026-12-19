// The connection: a WebSocket (state pushed on change, actions sent on it); polling over HTTP while it is down.
import { byId, post } from "../common.ts";
import type { Act, Action, Layout, Message, Reply, UiState } from "../generated/index.ts";

const page = document.documentElement.dataset;
/** which UI the show serves: a state from another one loads the page again */
const BUILD = page.build;
const WS_PORT = page.wsPort;

/** the show's state as last received (null before the first) */
export let state: UiState | null = null;
let draw: (s: UiState) => void = () => {};

/** The state as last received; the views run only once there is one. */
export function currentState(): UiState {
  if (!state) throw new Error("no state from the show yet");
  return state;
}

/** Draws every state that comes in with `render`, from now on. */
export function start(render: (s: UiState) => void): void {
  draw = render;
  poll();
  connect();
  setInterval(poll, 500);
}

/** Draws the last state again (after a change of the page's own). */
export function redraw(): void {
  if (state) draw(state);
}

function take(s: UiState): void {
  // a show with a newer page (it was built and started again meanwhile)
  if (s.build && s.build !== BUILD) {
    location.reload();
    return;
  }
  state = s;
  draw(s);
}

function showOffline(offline: boolean): void {
  byId("offline").style.display = offline ? "block" : "none";
}

let socket: WebSocket | null = null;
let socketFailures = 0;

function cookiePin(): string {
  return document.cookie.match(/(?:^|; )cnpin=([^;]*)/)?.[1] ?? "";
}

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
  opening.onmessage = (m) => {
    const received = JSON.parse(m.data) as UiState | Reply;
    if ("mes" in received) take(received);
    else if (received.error) byId("hint").textContent = received.error;
  };
  opening.onclose = () => {
    if (socket === opening) socket = null;
    // the show restarted (a new socket port): the page again
    if (++socketFailures >= 3) {
      fetch("/", { cache: "no-store" })
        .then((r) => {
          if (r.ok) location.reload();
        })
        .catch(() => {});
    }
    setTimeout(connect, 1000);
  };
}

function socketOpen(): boolean {
  return socket !== null && socket.readyState === WebSocket.OPEN;
}

/** On the socket; while it is down, as `body` to `url` over HTTP (and the state polled at once). */
function send(message: Message, url: string, body: unknown): void {
  if (socketOpen()) socket!.send(JSON.stringify(message));
  else
    post(url, body)
      .then(() => poll())
      .catch(() => {});
}

/** A message for the show (over HTTP while the socket is down). */
export function message(m: Message): void {
  send(m, "/api/message", m);
}

/** An action on the active ME (or `extra.me`); a scene's by its id (`extra.id`). */
export function act(action: Action, extra: Partial<Act> = {}): void {
  const body: Act = { action, me: state?.active ?? 0, ...extra };
  send({ act: body }, "/api/act", body);
}

/** The show's layout from now on. */
export function sendLayout(layout: Layout): void {
  send({ layout }, "/api/layout", { layout });
}

let polling = false;
/** The state over HTTP, while the socket is down. */
async function poll(): Promise<void> {
  if (polling || socketOpen()) return;
  polling = true;
  try {
    const response = await fetch("/api/state", { cache: "no-store" });
    if (response.status === 403) location.reload();
    const s = (await response.json()) as UiState;
    showOffline(false);
    take(s);
  } catch {
    showOffline(true);
  }
  polling = false;
}
