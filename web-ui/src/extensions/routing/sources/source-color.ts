import type { Outputs } from "../../../generated/index.ts";
import type { Source } from "../model/outputs/output.ts";

/** The colour of a source, for its card, its wires and its outputs: one per ME, light for the multiview. */
export function sourceColor(info: Outputs, { me, multiview }: Pick<Source, "me" | "multiview">): string {
  if (multiview) return "var(--light)";
  const index = Math.max(0, info.mes.findIndex(({ name }) => name === me));
  return `var(--me${index % 4})`;
}
