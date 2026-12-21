import { filledDisplay, outputKey, type OutputRoute } from "../outputs/output.ts";
import { findOutput, type Plan } from "./plan.ts";

/**
 * What of `wanted` can be done while the show runs. The rest waits for Apply, as the show starts again for it: another frame
 * rate, a DeckLink connector used, no longer used or in another mode, a full screen window on another display. (The same rule
 * as laterna-core's `Drastic`; the show refuses such a change that comes without Apply.)
 */
export function livePart(applied: Plan, wanted: Plan): Plan {
  const routes = wanted.routes.flatMap((route) => livePartOf(findOutput(applied, outputKey(route)), route));
  const stillUsed = applied.routes.filter((route) => connector(route) !== null && !findOutput(wanted, outputKey(route)));
  return { routes: [...routes, ...stillUsed], frameRate: applied.frameRate };
}

function livePartOf(was: OutputRoute | undefined, route: OutputRoute): OutputRoute[] {
  if (connector(route) !== (was ? connector(was) : null)) return was ? [{ ...route, decklink: was.decklink, open: was.open }] : [];
  return [was && movesFullScreen(was, route) ? { ...route, window: { ...route.window!, display: was.window!.display } } : route];
}

/** The DeckLink connector in use, and how; null: none. */
function connector({ decklink, open }: OutputRoute): string | null {
  return open && decklink !== undefined ? decklink : null;
}

function movesFullScreen(was: OutputRoute, route: OutputRoute): boolean {
  const [from, to] = [filledDisplay(was), filledDisplay(route)];
  return !!was.open && !!route.open && from !== null && to !== null && from !== to;
}
