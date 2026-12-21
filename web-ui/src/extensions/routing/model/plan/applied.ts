import type { Outputs, Surface } from "../../../../generated/index.ts";
import { sameJson } from "../../../../core/json/json.ts";
import { currentMes } from "../mes/me-edits.ts";
import { asShown, outputKey, type OutputRoute } from "../outputs/output.ts";
import { findMe, onNamesOf } from "./mes.ts";
import { findOutput, type Plan } from "./plan.ts";
import { findSurface, normalized } from "./surfaces.ts";

/** The routing as the show has it. */
export function appliedPlan(info: Outputs): Plan {
  return { mes: currentMes(info), surfaces: info.surfaces, routes: info.routes.map(asShown), frameRate: info.frameRate };
}

/** `plan` once the show has it: its MEs are those of the show. */
export function asApplied(plan: Plan): Plan {
  return { ...plan, mes: plan.mes.map((me) => ({ ...me, was: me.name })) };
}

/** `plan`, made from `before`, after the show itself went from `before` to `now` (a window closed at the computer, a change
 *  from another device): what `plan` changes stays, the rest follows the show. The MEs of the show are the same in both: with
 *  others it is another run. */
export function followShow(plan: Plan, before: Plan, now: Plan): Plan {
  // (on the names the MEs get in `plan`)
  const [old, shown] = [onNamesOf(before, plan), onNamesOf(now, plan)];
  const kept = shown.routes.flatMap((route) => {
    const was = findOutput(old, outputKey(route));
    const planned = findOutput(plan, outputKey(route));
    if (planned) return [followRoute(planned, was, route)];
    // (without one before it is new; else it is removed in `plan`, as is all that shows an ME removed there)
    return was || !(route.multiview || findMe(plan, route.me)) ? [] : [route];
  });
  const isNew = (route: OutputRoute) => !findOutput(before, outputKey(route)) && !findOutput(now, outputKey(route));
  const surfaces = followSurfaces(plan, old, shown);
  return {
    mes: plan.mes,
    surfaces,
    routes: normalized([...kept, ...plan.routes.filter(isNew)], surfaces),
    frameRate: plan.frameRate === before.frameRate ? now.frameRate : plan.frameRate,
  };
}

/** The surfaces as `followShow` has them: what `plan` changes stays, the rest follows the show. */
function followSurfaces(plan: Plan, before: Plan, now: Plan): Surface[] {
  const kept = now.surfaces.flatMap((surface) => {
    const [was, planned] = [findSurface(before, surface.id), findSurface(plan, surface.id)];
    if (planned) return [was ? followed(planned, was, surface) : planned];
    return was || !findMe(plan, surface.me) ? [] : [surface];
  });
  const isNew = ({ id }: Surface) => !findSurface(before, id) && !findSurface(now, id);
  return [...kept, ...plan.surfaces.filter(isNew)];
}

/** `now` with the settings in which `planned` differs from `was`. */
function followRoute(planned: OutputRoute, was: OutputRoute | undefined, now: OutputRoute): OutputRoute {
  return was ? followed(planned, was, now) : planned;
}

function followed<T extends object>(planned: T, was: T, now: T): T {
  const settings = Object.keys({ ...was, ...planned }) as (keyof T)[];
  const changed = settings.filter((setting) => !sameJson(planned[setting], was[setting]));
  return { ...now, ...Object.fromEntries(changed.map((setting) => [setting, planned[setting]])) };
}
