import type { Outputs } from "../../../../generated/index.ts";
import { parseDeckLink } from "./decklink.ts";
import { feedLabel } from "./feeds.ts";
import { isFloating, type OutputRoute, type Source } from "./output.ts";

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
  if (route.window) {
    const shows = route.multiview ? "Multiview" : route.me;
    if (isFloating(route)) return { icon: "WIN", name: `Floating window ${shows}`, what: "a window on the main display" };
    return { icon: "HDMI", name: `HDMI ${shows}`, what: displayName(route.display!, info) };
  }
  if (route.decklink !== undefined) {
    const { device } = parseDeckLink(route.decklink);
    return { icon: "SDI", name: `DeckLink ${device}`, what: info.devices.find(({ id }) => id === device)?.name ?? `device ${device} (not found now)` };
  }
  return { icon: "SY", name: `Syphon “${route.syphon}”`, what: "for other apps on this Mac" };
}

export function displayName(display: number, info: Outputs): string {
  return info.displays[display] ?? `display ${display} (not connected now)`;
}

/** What an output shows: "STAGE PROGRAM", "Multiview". */
export function sourceName({ me, feed, multiview }: Source, between = " "): string {
  return multiview ? "Multiview" : `${me}${between}${feedLabel(feed)}`;
}
