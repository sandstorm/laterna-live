// The connection: a WebSocket (state pushed on change, actions sent on it); polling over HTTP while it is down.
import { $, post } from "../common.js";

const html = document.documentElement.dataset;
/** which UI the show serves: a state from another one loads the page again */
const BUILD = html.build;
const WS_PORT = html.wsPort;

/** the show's state as last received */
export let state = null;
let draw = () => {};

/** draws every state that comes in with `render`, from now on */
export function start(render) {
  draw = render;
  poll();
  connect();
  setInterval(poll, 500);
}

/** draws the last state again (after a change of the page's own) */
export function redraw() {
  if (state) draw(state);
}

function take(s) {
  // a show with a newer page (it was built and started again meanwhile)
  if (s.build && s.build !== BUILD) return location.reload();
  state = s;
  draw(s);
}

let ws = null, wsFails = 0;
const cookiePin = () => (document.cookie.match(/(?:^|; )cnpin=([^;]*)/) ?? [])[1] ?? "";
function connect() {
  let sock;
  try { sock = new WebSocket(`ws://${location.hostname}:${WS_PORT}/?pin=${encodeURIComponent(cookiePin())}`); } catch (e) { return setTimeout(connect, 2000); }
  sock.onopen = () => { ws = sock; wsFails = 0; $("offline").style.display = "none"; };
  sock.onmessage = (m) => {
    const v = JSON.parse(m.data);
    if (v.mes) take(v);
    else if (v.error) $("hint").textContent = v.error;
  };
  sock.onclose = () => {
    if (ws === sock) ws = null;
    // the show restarted (a new socket port): the page again
    if (++wsFails >= 3) fetch("/", { cache: "no-store" }).then((r) => { if (r.ok) location.reload(); }).catch(() => {});
    setTimeout(connect, 1000);
  };
}

function send(msg, url, body) {
  if (ws && ws.readyState === 1) ws.send(JSON.stringify(msg));
  else post(url, body).then(() => poll()).catch(() => {});
}
/** a message for the socket, over HTTP while it is down */
export function message(msg) {
  send(msg, "/api/message", msg);
}
/** an action on the active ME (or `extra.me`); a scene's by its id (`extra.id`) */
export function act(action, extra) {
  const body = { action, me: state?.active ?? 0, ...extra };
  send({ act: body }, "/api/act", body);
}
/** the show's layout from now on */
export function sendLayout(layout) {
  send({ layout }, "/api/layout", { layout });
}

let inflight = false;
function poll() {
  if (inflight || (ws && ws.readyState === 1)) return;
  inflight = true;
  fetch("/api/state", { cache: "no-store" })
    .then((r) => { if (r.status === 403) location.reload(); return r.json(); })
    .then((s) => { $("offline").style.display = "none"; take(s); })
    .catch(() => { $("offline").style.display = "block"; })
    .finally(() => { inflight = false; });
}
