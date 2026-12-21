import type { Outputs, OutputWindowState } from "../../../../generated/index.ts";
import { MULTIVIEW, outputKey, type OutputRoute, type Source } from "../outputs/output.ts";
import { addOutput, changeOutput, findOutput, type Plan } from "./plan.ts";

/** The routing as the show has it, with the windows as they are now: also those opened at the computer without a route. */
export function appliedPlan(info: Outputs): Plan {
  const routes = info.routes.map((route): OutputRoute => {
    if (!route.window) return { ...route, open: route.open !== false };
    const window = windowOf(info, route);
    return { ...route, me: route.me ?? "", open: !!window?.open, display: window?.display ?? null };
  });
  return withRoutes({ routes, frameRate: info.frameRate }, windowRoutes(info, (window) => window.has));
}

/** Windows opened or closed at the computer meanwhile, taken into the routing in effect and into the one being edited
 *  (where that says something else, it stays). The same plans when there was nothing. */
export function followWindows(applied: Plan, draft: Plan, info: Outputs): { applied: Plan; draft: Plan } {
  const opened = windowRoutes(info, (window) => window.open).filter((route) => !findOutput(applied, outputKey(route)));
  const now = { applied: withRoutes(applied, opened), draft: withRoutes(draft, opened) };
  for (const route of applied.routes) {
    const open = !!windowOf(info, route)?.open;
    if (!route.window || route.open === open) continue;
    const key = outputKey(route);
    now.applied = changeOutput(now.applied, key, { open });
    if (findOutput(draft, key)?.open === route.open) now.draft = changeOutput(now.draft, key, { open });
  }
  return now;
}

/** The window an output shows in. (The multiview's is under "", as its route has no ME.) */
function windowOf(info: Outputs, { me }: Pick<Source, "me">): OutputWindowState | undefined {
  return info.windows?.[me ?? ""];
}

/** Routes for the windows that `which` picks. */
function windowRoutes(info: Outputs, which: (window: OutputWindowState) => boolean): OutputRoute[] {
  const sources: Source[] = [...info.mes.map(({ name }) => ({ me: name, feed: "program" })), MULTIVIEW];
  return sources.flatMap((source) => {
    const window = windowOf(info, source);
    return window && which(window) ? [{ window: true, ...source, ftb: true, open: window.open, display: window.display }] : [];
  });
}

/** `plan` with those of `routes` whose output it does not have. */
function withRoutes(plan: Plan, routes: OutputRoute[]): Plan {
  return routes.filter((route) => !findOutput(plan, outputKey(route))).reduce(addOutput, plan);
}
