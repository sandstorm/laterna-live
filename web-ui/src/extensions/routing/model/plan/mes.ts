import type { MeEdit } from "../../../../generated/index.ts";
import type { Plan } from "./plan.ts";

export function findMe({ mes }: Pick<Plan, "mes">, name: string): MeEdit | undefined {
  return mes.find((me) => me.name === name);
}

export function addMe(plan: Plan, me: MeEdit): Plan {
  return { ...plan, mes: [...plan.mes, me] };
}

/** The ME called `name` with other settings; its surfaces and outputs follow its name. */
export function changeMe(plan: Plan, name: string, changed: MeEdit): Plan {
  const follow = <T extends { me: string }>(each: T): T => (each.me === name ? { ...each, me: changed.name } : each);
  const routes = plan.routes.map((route) => (route.multiview ? route : follow(route)));
  return { ...plan, mes: plan.mes.map((me) => (me.name === name ? changed : me)), surfaces: plan.surfaces.map(follow), routes };
}

/** Without that ME, and without its surfaces and outputs. */
export function removeMe(plan: Plan, name: string): Plan {
  const routes = plan.routes.filter((route) => route.multiview || route.me !== name);
  return { ...plan, mes: plan.mes.filter((me) => me.name !== name), surfaces: plan.surfaces.filter((surface) => surface.me !== name), routes };
}

/** The same ME, whatever it is called: the one it is in the show; a new one only by its name. */
export function isSameMe(a: MeEdit, b: MeEdit): boolean {
  return a.was === null ? b.was === null && a.name === b.name : a.was === b.was;
}

/** The surfaces and routes of `plan` on the names its MEs have in `other`; those of an ME that is not there stay. */
export function onNamesOf(plan: Plan, other: Pick<Plan, "mes">): Plan {
  const nameThere = (name: string) => {
    const me = findMe(plan, name);
    return (me && other.mes.find((there) => isSameMe(me, there))?.name) ?? name;
  };
  const surfaces = plan.surfaces.map((surface) => ({ ...surface, me: nameThere(surface.me) }));
  return { ...plan, surfaces, routes: plan.routes.map((route) => (route.multiview ? route : { ...route, me: nameThere(route.me) })) };
}

/** Whether the sections on the ME called `name` wait with it: it is new, or its surface gets another size. */
export function isSizeWaiting(applied: Plan, wanted: Plan, name: string): boolean {
  const me = findMe(wanted, name);
  if (!me) return false;
  const now = applied.mes.find((each) => isSameMe(each, me));
  return !now || now.width !== me.width || now.height !== me.height;
}
