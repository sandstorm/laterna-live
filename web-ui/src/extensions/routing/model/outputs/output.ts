import type { SetupRoute } from "../../../../generated/index.ts";

/** An output and what it shows; with `multiview` it is the multiview, not a feed of an ME (`me` is empty then). */
export type OutputRoute = SetupRoute;

/** What an output can show: a feed of an ME, or the multiview. */
export type Source = Pick<OutputRoute, "me" | "feed" | "multiview">;

export const MULTIVIEW: Source = { me: "", feed: "program", multiview: true };

/** Tells sources apart. */
export function sourceKey({ me, feed, multiview }: Source): string {
  return multiview ? "multiview" : `${me}/${feed}`;
}

/** An output's identity: what stays when its settings change (the window of an ME or of the multiview, a DeckLink device,
 *  a Syphon name). */
export function outputKey(route: Omit<OutputRoute, "feed">): string {
  if (route.window) return route.multiview ? "multiview" : `window:${route.me}`;
  if (route.decklink !== undefined) return `decklink:${route.decklink.split(":")[0]}`;
  return `syphon:${route.syphon}`;
}

/** A window that is on no display: it floats on the computer's desktop. */
export function isFloating(route: OutputRoute): boolean {
  return !!route.window && (route.display === null || route.display === undefined);
}
