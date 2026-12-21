import type { Show } from "../../../core/show/show.ts";
import { findMe } from "../model/plan/mes.ts";
import type { Plan } from "../model/plan/plan.ts";

/** What is on program at the ME called `me` in `plan`, as its scene's thumbnail; null: nothing, or no thumbnail. */
export function programPicture(show: Show, plan: Plan, me: string): string | null {
  const { show: setup, live } = show.state;
  // (the show knows it by the name it has there now)
  const now = findMe(plan, me)?.was ?? me;
  const scene = live.mes.find(({ name }) => name === now)?.program?.scene;
  return setup.scenes.find(({ id }) => id === scene)?.thumbnail ?? null;
}
