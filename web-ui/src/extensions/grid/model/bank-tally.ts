import type { Me } from "../../../generated/index.ts";

/** What of a bank the ME shows: a scene of it on program (or in a key on air), on preview (or in a key armed). */
export interface BankTally {
  readonly program: boolean;
  readonly preview: boolean;
}

/** The tally of the bank of these scene ids (empty places null) on `me`. */
export function bankTally(me: Pick<Me, "program" | "preview" | "dsks" | "transitionPosition">, ids: readonly (string | null)[]): BankTally {
  const has = (id: string | null | undefined) => id != null && ids.includes(id);
  const mixingIn = me.transitionPosition != null && has(me.preview?.scene);
  return {
    program: mixingIn || has(me.program?.scene) || me.dsks.some((dsk) => dsk.level > 0 && has(dsk.source)),
    preview: has(me.preview?.scene) || me.dsks.some((dsk) => dsk.tie && has(dsk.source)),
  };
}
