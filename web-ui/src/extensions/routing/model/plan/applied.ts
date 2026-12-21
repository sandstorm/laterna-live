import type { Outputs } from "../../../../generated/index.ts";
import { sameJson } from "../../../../core/json/json.ts";
import { asShown, outputKey, type OutputRoute } from "../outputs/output.ts";
import { findOutput, type Plan } from "./plan.ts";

/** The routing as the show has it. */
export function appliedPlan(info: Outputs): Plan {
  return { routes: info.routes.map(asShown), frameRate: info.frameRate };
}

/** `plan`, made from `before`, after the show itself went from `before` to `now` (a window closed at the computer, a change
 *  from another device): what `plan` changes stays, the rest follows the show. */
export function followShow(plan: Plan, before: Plan, now: Plan): Plan {
  const kept = now.routes.flatMap((route) => {
    const was = findOutput(before, outputKey(route));
    const planned = findOutput(plan, outputKey(route));
    if (planned) return [followRoute(planned, was, route)];
    // (without one before it is new; else it is removed in `plan`)
    return was ? [] : [route];
  });
  const isNew = (route: OutputRoute) => !findOutput(before, outputKey(route)) && !findOutput(now, outputKey(route));
  return {
    routes: [...kept, ...plan.routes.filter(isNew)],
    frameRate: plan.frameRate === before.frameRate ? now.frameRate : plan.frameRate,
  };
}

/** `now` with the settings in which `planned` differs from `was`. */
function followRoute(planned: OutputRoute, was: OutputRoute | undefined, now: OutputRoute): OutputRoute {
  if (!was) return planned;
  const settings = Object.keys({ ...was, ...planned }) as (keyof OutputRoute)[];
  const changed = settings.filter((setting) => !sameJson(planned[setting], was[setting]));
  return { ...now, ...Object.fromEntries(changed.map((setting) => [setting, planned[setting]])) };
}
