import type { MeEdit } from "../../../../generated/index.ts";
import type { OutputRoute } from "../outputs/output.ts";
import type { Plan } from "./plan.ts";

export function findMe({ mes }: Pick<Plan, "mes">, name: string): MeEdit | undefined {
  return mes.find((me) => me.name === name);
}

export function addMe(plan: Plan, me: MeEdit): Plan {
  return { ...plan, mes: [...plan.mes, me] };
}

/** The ME called `name` with other settings; its outputs follow its name. */
export function changeMe(plan: Plan, name: string, changed: MeEdit): Plan {
  const follow = (route: OutputRoute) => (route.me === name ? { ...route, me: changed.name } : route);
  return { ...plan, mes: plan.mes.map((me) => (me.name === name ? changed : me)), routes: plan.routes.map(follow) };
}

/** Without that ME, and without its outputs. */
export function removeMe(plan: Plan, name: string): Plan {
  return { ...plan, mes: plan.mes.filter((me) => me.name !== name), routes: plan.routes.filter((route) => route.multiview || route.me !== name) };
}

/** The same ME, whatever it is called: the one it is in the show; a new one only by its name. */
export function isSameMe(a: MeEdit, b: MeEdit): boolean {
  return a.was === null ? b.was === null && a.name === b.name : a.was === b.was;
}

/** The routes of `plan` on the names its MEs have in `other`; those of an ME that is not there stay. */
export function onNamesOf(plan: Plan, other: Pick<Plan, "mes">): Plan {
  const nameThere = (name: string) => {
    const me = findMe(plan, name);
    return (me && other.mes.find((there) => isSameMe(me, there))?.name) ?? name;
  };
  return { ...plan, routes: plan.routes.map((route) => (route.multiview ? route : { ...route, me: nameThere(route.me) })) };
}

/** Whether the sections on the ME called `name` wait with it: it is new, or its surface gets another size. */
export function isSizeWaiting(applied: Plan, wanted: Plan, name: string): boolean {
  const me = findMe(wanted, name);
  if (!me) return false;
  const now = applied.mes.find((each) => isSameMe(each, me));
  return !now || now.width !== me.width || now.height !== me.height;
}
