import type { MeEdit, Surface } from "../../../../generated/index.ts";
import { sameJson } from "../../../../core/json/json.ts";
import { filledDisplay, outputKey, type OutputRoute } from "../outputs/output.ts";
import { findMe, isSizeWaiting, onNamesOf } from "./mes.ts";
import { findOutput, type Plan } from "./plan.ts";
import { findSurface, normalized } from "./surfaces.ts";

/**
 * What of `wanted` can be done while the show runs. The rest waits for Apply, as the show or an ME starts again for it: another
 * frame rate, other MEs, a DeckLink connector used, no longer used, in another mode or sent to from another ME or the multiview, a
 * full screen window on another display.
 * (The same rule as laterna-core's `Drastic`; the show refuses such a change that comes without Apply.) With an ME waits what
 * was made for it: the sections on its new size, the surfaces and outputs of a new one; the outputs of a removed one go on until
 * then. Surfaces are never waited for themselves: another input or name is live, but not another ME while a DeckLink output is on
 * it.
 */
export function livePart(applied: Plan, wanted: Plan): Plan {
  const routes: readonly OutputRoute[] = wanted.routes.flatMap((route) => {
    const was = findOutput(applied, outputKey(route));
    const onMesNow = withMesNow(applied, wanted, was, route);
    return onMesNow ? livePartOf(was, onMesNow) : [];
  });
  const isGoing = (route: OutputRoute) => connector(route) !== null || goesWithItsMe(wanted, route);
  const stillUsed = applied.routes.filter((route) => !findOutput(wanted, outputKey(route)) && isGoing(route));
  const live = stillUsed.reduce((sofar, route) => inItsPlace(applied, sofar, route), routes);
  const surfaces = liveSurfaces(applied, wanted, live);
  return { mes: applied.mes, surfaces, routes: normalized(live, surfaces), frameRate: applied.frameRate };
}

/** The surfaces of `wanted` on the MEs as they are now: one on a new ME waits (as it is now, if it is there), as does another ME
 *  for one with a DeckLink output on it; one that is to go stays while an output that goes on is on it. */
function liveSurfaces(applied: Plan, wanted: Plan, routes: readonly OutputRoute[]): Surface[] {
  const now = wanted.surfaces.flatMap((surface) => {
    const me = findMe(wanted, surface.me);
    const was = findSurface(applied, surface.id);
    if (me?.was === null) return was ?? [];
    const asked = { ...surface, me: me?.was ?? surface.me };
    const movesCards = was && was.me !== asked.me && applied.routes.some((route) => route.surface === was.id && connector(route) !== null);
    return [movesCards ? { ...asked, me: was.me, feed: was.feed } : asked];
  });
  const stillUsed = applied.surfaces.filter(({ id }) => !findSurface({ surfaces: now }, id) && routes.some((route) => route.surface === id));
  return [...now, ...stillUsed];
}

/** `routes` with `route`, after the output it comes after in `applied`. */
function inItsPlace({ routes: before }: Plan, routes: readonly OutputRoute[], route: OutputRoute): OutputRoute[] {
  const earlier = before.slice(0, before.indexOf(route)).map(outputKey);
  const place = routes.findLastIndex((each) => earlier.includes(outputKey(each))) + 1;
  return [...routes.slice(0, place), route, ...routes.slice(place)];
}

/** The one ME, by its name now, that starts again for `wanted` while the others go on; null: the whole show does. (The same rule
 *  as laterna-core's `one_changed`.) */
export function startsAlone(applied: Plan, wanted: Plan): string | null {
  const isSameOtherwise = wanted.frameRate === applied.frameRate && sameJson(connectors(applied), connectors(onNamesOf(wanted, applied)));
  const moves = wanted.routes.some((route) => movesFullScreen(findOutput(applied, outputKey(route)), route));
  return isSameOtherwise && !moves ? oneChanged(applied.mes, wanted.mes) : null;
}

function oneChanged(now: readonly MeEdit[], wanted: readonly MeEdit[]): string | null {
  const names = (mes: readonly MeEdit[]) => mes.map(({ was }) => was);
  const changed = now.filter((me, k) => !sameJson(me, wanted[k]));
  return sameJson(names(now), names(wanted)) && changed.length === 1 ? changed[0].name : null;
}

/** `route` on the MEs as they are now; null: it has nothing to show yet. */
function withMesNow(applied: Plan, wanted: Plan, was: OutputRoute | undefined, route: OutputRoute): OutputRoute | null {
  if (route.multiview) return route;
  const me = findMe(wanted, route.me);
  if (me && me.was === null) return was ? { ...route, me: was.me, feed: was.feed, multiview: was.multiview, surface: was.surface, section: was.section } : null;
  const section = isSizeWaiting(applied, wanted, route.me) ? was?.section : route.section;
  return { ...route, me: me?.was ?? route.me, section };
}

function goesWithItsMe({ mes }: Plan, { me, multiview }: OutputRoute): boolean {
  return !multiview && !mes.some(({ was }) => was === me);
}

function livePartOf(was: OutputRoute | undefined, route: OutputRoute): OutputRoute[] {
  if (connector(route) !== (was ? connector(was) : null)) return was ? [{ ...route, ...(isMoved(was, route) ? sending(was) : {}), decklink: was.decklink, open: was.open }] : [];
  return [was && movesFullScreen(was, route) ? { ...route, window: { ...route.window!, display: was.window!.display } } : route];
}

/** The DeckLink connector in use, how, and what sends to it; null: none. */
function connector(route: OutputRoute): string | null {
  return route.open && route.decklink !== undefined ? `${route.decklink} ${sender(route)}` : null;
}

/** The ME that sends to the output, or the multiview: each sends from a thread of its own. */
function sender({ me, multiview }: OutputRoute): string {
  return multiview ? "(multiview)" : me;
}

/** An open card that another thread is to send to. */
function isMoved(was: OutputRoute, route: OutputRoute): boolean {
  return !!was.open && sender(was) !== sender(route);
}

/** What `route` shows and where on its ME. */
function sending({ me, feed, multiview, surface, section }: OutputRoute): Partial<OutputRoute> {
  return { me, feed, multiview, surface, section };
}

function connectors({ routes }: Plan): string[] {
  return routes.flatMap((route) => connector(route) ?? []).sort();
}

function movesFullScreen(was: OutputRoute | undefined, route: OutputRoute): boolean {
  const [from, to] = [was ? filledDisplay(was) : null, filledDisplay(route)];
  return !!was?.open && !!route.open && from !== null && to !== null && from !== to;
}
