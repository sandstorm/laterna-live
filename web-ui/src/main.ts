// The page: connects to the show, and with the first state it activates the extensions.
import { isWhole, Show } from "./core/show/show.ts";
import { extensions } from "./extensions.ts";
import { Actions } from "./hosts/actions/actions.ts";
import { Connection } from "./hosts/connection/connection.ts";
import { Controls } from "./hosts/controls/controls.ts";
import { activateAll } from "./hosts/extension-host/extension-host.ts";
import { AppWindow, LIVE } from "./hosts/window/window.ts";

const window = new AppWindow(document.body, firstScreen());
let show: Show | null = null;

const connection = new Connection({
  onState(parts) {
    if (show) return show.receive(parts);
    if (!isWhole(parts)) return;
    show = new Show(parts, { deliver: (commands) => connection.send(commands), nextFrame: requestAnimationFrame.bind(globalThis) });
    activateAll(extensions, { show, window, actions: new Actions(), controls: new Controls() });
  },
  onError: (message) => window.showMessage(message),
  onOnline: (online) => window.setOnline(online),
});

// (the PIN goes from the address bar: the cookie holds it now)
if (location.search.includes("pin=")) history.replaceState(null, "", location.pathname + location.hash);
connection.start();

/** The screen the address asks for: `/setup`, `#scenes`, `#timelines`; else the live one. */
function firstScreen(): string {
  if (location.pathname === "/setup") return "routing";
  return location.hash.slice(1) || LIVE;
}
