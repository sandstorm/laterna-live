import type { Surface } from "../../../../generated/index.ts";
import { sameJson } from "../../../../core/json/json.ts";
import { outputKey, type OutputRoute, type Source } from "../outputs/output.ts";
import { findMe } from "./mes.ts";
import { findOutput, type Plan } from "./plan.ts";

/** What a surface's input can be: a feed of an ME. */
export type SurfaceInput = Pick<Surface, "me" | "feed">;

/** The key the board knows a surface by, beside the outputs' keys. */
export function surfaceKey(id: number): string {
  return `surface:${id}`;
}

/** The surface whose `surfaceKey` this is; null: it is an output's. */
export function surfaceOfKey(key: string | null): number | null {
  const id = /^surface:(\d+)$/.exec(key ?? "")?.[1];
  return id === undefined ? null : Number(id);
}

export function findSurface({ surfaces }: Pick<Plan, "surfaces">, id: number | null | undefined): Surface | undefined {
  return surfaces.find((surface) => surface.id === id);
}

/** The outputs on the surface. */
export function outputsOn({ routes }: Pick<Plan, "routes">, id: number): OutputRoute[] {
  return routes.filter((route) => route.surface === id);
}

/** The first number no surface has in any of `plans` (one that is to go keeps its number until the show has it). */
export function freeSurfaceId(plans: readonly Plan[]): number {
  const ids = plans.flatMap(({ surfaces }) => surfaces.map(({ id }) => id));
  return Math.max(0, ...ids) + 1;
}

/** A name no surface has: "Surface 2". */
export function freeSurfaceName({ surfaces }: Plan): string {
  let k = surfaces.length + 1;
  while (surfaces.some(({ name }) => name === `Surface ${k}`)) k++;
  return `Surface ${k}`;
}

export function addSurface(plan: Plan, surface: Surface): Plan {
  return { ...plan, surfaces: [...plan.surfaces, surface] };
}

/** The surface with another name or input; its outputs go with its input. */
export function changeSurface(plan: Plan, id: number, change: Partial<Pick<Surface, "name" | "me" | "feed">>): Plan {
  const surfaces = plan.surfaces.map((surface) => (surface.id === id ? { ...surface, ...change } : surface));
  return { ...plan, surfaces, routes: normalized(plan.routes, surfaces) };
}

/** Without the surface: its outputs stay on its feed, and show all of the picture. */
export function removeSurface(plan: Plan, id: number): Plan {
  const routes = plan.routes.map((route) => (route.surface === id ? { ...route, surface: undefined, section: undefined } : route));
  return { ...plan, surfaces: plan.surfaces.filter((surface) => surface.id !== id), routes };
}

/** The output with `key` on the surface: it shows the surface's input; a section it had on the same ME stays. */
export function putOnSurface(plan: Plan, key: string, id: number): Plan {
  const surface = findSurface(plan, id);
  if (!surface) return plan;
  const on = (route: OutputRoute): OutputRoute => {
    const section = route.surface !== undefined && route.me === surface.me ? route.section : undefined;
    return { ...route, me: surface.me, feed: surface.feed, multiview: undefined, surface: id, section };
  };
  return { ...plan, routes: plan.routes.map((route) => (outputKey(route) === key ? on(route) : route)) };
}

/** The output with `key` directly on `source`, off any surface: it shows all of the picture. */
export function putOnSource(plan: Plan, key: string, { me, feed, multiview }: Source): Plan {
  const on = (route: OutputRoute): OutputRoute => ({ ...route, me, feed, multiview: multiview || undefined, surface: undefined, section: undefined });
  return { ...plan, routes: plan.routes.map((route) => (outputKey(route) === key ? on(route) : route)) };
}

/** Whether the picture that the output shows a section of is not in the show yet: it goes to another surface or ME in `draft`, or
 *  its ME gets another size. */
export function isPictureWaiting(applied: Plan, draft: Plan, key: string): boolean {
  const pictureIn = (plan: Plan) => {
    const route = findOutput(plan, key);
    const me = findMe(plan, route?.me ?? "");
    return { surface: route?.surface, me: me?.was, width: me?.width, height: me?.height };
  };
  return !sameJson(pictureIn(applied), pictureIn(draft));
}

/** `routes` as `surfaces` have them (as laterna-core's `surface::normalized`): one on a surface shows its input; one without a
 *  surface, or on one that is gone, has no section. */
export function normalized(routes: readonly OutputRoute[], surfaces: readonly Surface[]): OutputRoute[] {
  return routes.map((route) => {
    const surface = route.multiview ? undefined : findSurface({ surfaces }, route.surface);
    if (!surface) return route.surface === undefined && route.section === undefined ? route : { ...route, surface: undefined, section: undefined };
    return route.me === surface.me && route.feed === surface.feed ? route : { ...route, me: surface.me, feed: surface.feed };
  });
}
