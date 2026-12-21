import type { Source } from "../model/outputs/output.ts";
import type { Plan } from "../model/plan/plan.ts";

/** The colour of a source, for its card, its wires and its outputs: one per ME, light for the multiview. */
export function sourceColor({ mes }: Plan, { me, multiview }: Pick<Source, "me" | "multiview">): string {
  if (multiview) return "var(--light)";
  const index = Math.max(0, mes.findIndex(({ name }) => name === me));
  return `var(--me${index % 4})`;
}
