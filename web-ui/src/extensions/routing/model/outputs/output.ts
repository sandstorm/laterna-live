import type { OutputWindow, Route } from "../../../../generated/index.ts";

/** An output and what it shows; with `multiview` it is the multiview, not a feed of an ME (`me` is empty then). */
export type OutputRoute = Route;

/** What an output can show: a feed of an ME, or the multiview. */
export type Source = Pick<OutputRoute, "me" | "feed" | "multiview">;

export const MULTIVIEW: Source = { me: "", feed: "program", multiview: true };

/** Tells sources apart. */
export function sourceKey({ me, feed, multiview }: Source): string {
  return multiview ? "multiview" : `${me}/${feed}`;
}

/** An output's identity: what stays when its settings change (a window's number, a DeckLink device, a Syphon name). */
export function outputKey(route: Pick<OutputRoute, "window" | "decklink" | "syphon">): string {
  if (route.window) return `window:${route.window.id}`;
  if (route.decklink !== undefined) return `decklink:${route.decklink.split(":")[0]}`;
  return `syphon:${route.syphon}`;
}

/** The display a window is on; without a choice the main one, the first. */
export function displayOf(window: OutputWindow): number {
  return window.display ?? 0;
}

/** The display that this output fills; null: none (no window, or one that is not full screen). */
export function filledDisplay({ window }: OutputRoute): number | null {
  return window?.fullScreen ? displayOf(window) : null;
}

/** The route as the show has it: what is left out is said, what does not go with its source is not. So the same routes are the
 *  same JSON. */
export function asShown(route: OutputRoute): OutputRoute {
  const isDimmed = !route.multiview && (route.trim ?? 1) < 1;
  return {
    ...route,
    name: route.name || undefined,
    multiview: route.multiview || undefined,
    ...onSurface(route),
    ftb: route.multiview ? true : (route.ftb ?? true),
    trim: isDimmed ? route.trim : undefined,
    open: route.open !== false,
  };
}

/** Its surface and section: only an output on a surface has a section, the multiview neither. */
function onSurface({ multiview, surface, section }: OutputRoute): Pick<OutputRoute, "surface" | "section"> {
  return multiview || surface === undefined ? { surface: undefined, section: undefined } : { surface, section };
}
