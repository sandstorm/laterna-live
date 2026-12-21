import type { MeEdit, Outputs } from "../../../../generated/index.ts";

/** The keys an ME has where show.json does not say. */
export const USUAL_DSKS = 2;

const MOST_MES = 8;
const MOST_DSKS = 8;
const LONGEST_NAME = 24;
const SIZES = { least: 16, most: 8192 };
const RATES = { least: 1, most: 240 };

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

/** Why the show would not take `me` beside `others` (as show.json's MEs are checked); null: it does. */
export function meError(me: MeEdit, others: readonly MeEdit[]): string | null {
  if (others.length >= MOST_MES) return `at most ${MOST_MES} MEs`;
  if (!isName(me.name)) return `"${me.name}": an ME's name has 1 to ${LONGEST_NAME} characters`;
  if (others.some(({ name }) => name === me.name)) return `two MEs are called ${me.name}`;
  if (!isWhole(me.width, SIZES)) return `width is ${SIZES.least} to ${SIZES.most}`;
  if (!isWhole(me.height, SIZES)) return `height is ${SIZES.least} to ${SIZES.most}`;
  if (!isWhole(me.dsks ?? USUAL_DSKS, { least: 0, most: MOST_DSKS })) return `at most ${MOST_DSKS} DSKs`;
  if (!isWithin(me.frameRate ?? RATES.least, RATES)) return `the frame rate is ${RATES.least} to ${RATES.most}`;
  return null;
}

/** (show.json uses "*" and "internal" for something else) */
function isName(name: string): boolean {
  return name !== "" && [...name].length <= LONGEST_NAME && !["*", "internal"].includes(name);
}

interface Limits {
  readonly least: number;
  readonly most: number;
}

function isWhole(value: number | null, limits: Limits): boolean {
  return value !== null && Number.isInteger(value) && isWithin(value, limits);
}

function isWithin(value: number, { least, most }: Limits): boolean {
  return value >= least && value <= most;
}
