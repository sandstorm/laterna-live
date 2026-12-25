import type { MeEdit, Outputs } from "../../../../generated/index.ts";

/** The keys an ME has where show.json does not say. */
export const USUAL_DSKS = 2;

/** The MEs as they are. */
export function currentMes(info: Outputs): MeEdit[] {
  return info.mes.map(({ name, size }) => {
    const configured = info.show?.mes.find((me) => me.name === name);
    return { was: name, name, width: size[0], height: size[1], dsks: configured?.dsks ?? null, frameRate: configured?.frameRate ?? null };
  });
}

/** An ME to begin with, after `mes`. */
export function newMe(mes: readonly MeEdit[]): MeEdit {
  return { was: null, name: `ME ${mes.length + 1}`, width: 1920, height: 1080, dsks: null, frameRate: null };
}

/** What `edited` changes in the ME it was, in words. */
export function meChanges(was: MeEdit, edited: MeEdit, showRate: number): string[] {
  const rate = ({ frameRate }: MeEdit) => (frameRate === null ? `the show's ${showRate} fps` : `${frameRate} fps`);
  const keys = ({ dsks }: MeEdit) => `${dsks ?? USUAL_DSKS} DSKs`;
  const sides = [(me: MeEdit) => me.name, sizeOf, keys, rate].map((words) => [words(was), words(edited)]);
  return sides.filter(([before, after]) => before !== after).map(([before, after]) => `${before} → ${after}`);
}

/** "1920×1080". */
export function sizeOf({ width, height }: MeEdit): string {
  return `${width ?? "?"}×${height ?? "?"}`;
}
