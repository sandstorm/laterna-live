import type { Outputs, OutputWindow } from "../../../../generated/index.ts";
import { parseDeckLink } from "./decklink.ts";
import { feedLabel } from "./feeds.ts";
import { displayOf, type OutputRoute, type Source } from "./output.ts";

/** An output as its card shows it. */
export interface Title {
  /** the kind of connection, in a few letters */
  readonly icon: string;
  /** as the operator calls it, else as it calls itself */
  readonly name: string;
  /** what it is; for one with a name also what it calls itself */
  readonly what: string;
}

export function titleOf(route: OutputRoute, info: Outputs): Title {
  const own = ownTitle(route, info);
  return route.name ? { icon: own.icon, name: route.name, what: `${own.name} · ${own.what}` } : own;
}

/** As it calls itself. */
export function ownTitle(route: OutputRoute, info: Outputs): Title {
  if (route.window) return { icon: route.window.fullScreen ? "HDMI" : "WIN", name: `Window ${route.window.id}`, what: placeOf(route.window, info) };
  if (route.decklink !== undefined) {
    const { device } = parseDeckLink(route.decklink);
    return { icon: "SDI", name: `DeckLink ${device}`, what: info.devices.find(({ id }) => id === device)?.name ?? `device ${device} (not found now)` };
  }
  return { icon: "SY", name: `Syphon “${route.syphon}”`, what: "for other apps on this Mac" };
}

/** Where a window is: "full screen on Beamer". */
export function placeOf(window: OutputWindow, info: Outputs): string {
  const display = displayName(displayOf(window), info);
  if (window.fullScreen) return `full screen on ${display}`;
  return `windowed on ${display}${window.keepAfloat ? ", kept afloat" : ""}`;
}

export function displayName(display: number, info: Outputs): string {
  return info.displays[display] ?? `display ${display + 1} (not connected now)`;
}

/** What an output shows: "STAGE PROGRAM", "Multiview". */
export function sourceName({ me, feed, multiview }: Source, between = " "): string {
  return multiview ? "Multiview" : `${me}${between}${feedLabel(feed)}`;
}
