import type { Me } from "../../../../generated/index.ts";
import type { Plan } from "../plan/plan.ts";

/** The MEs whose picture is seen now: something on program or on a key, not faded to black, and an output that is on. */
export function onAirMes(mes: readonly Me[], { routes }: Plan): string[] {
  const hasPicture = (me: Me) => (me.program !== null || me.dsks.some(({ onAir }) => onAir)) && !me.fadeToBlack?.on;
  return mes.filter((me) => hasPicture(me) && routes.some((route) => route.me === me.name && route.open)).map(({ name }) => name);
}
