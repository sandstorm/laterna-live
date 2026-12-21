/** A place in an ME's banks. */
export interface Place {
  readonly bank: number;
  readonly column: number;
}

/** An ME's banks: per bank, per column, a scene's id (null: free). */
export type Slots = readonly (readonly (string | null)[])[];

/** A scene on its way: from a place (null: from the scenes below the banks) to a place (null: out of the banks). */
export interface Move {
  readonly id: string;
  readonly from: Place | null;
  readonly to: Place | null;
}

export function samePlace(a: Place | null | undefined, b: Place | null | undefined): boolean {
  return a === b || (!!a && !!b && a.bank === b.bank && a.column === b.column);
}

/**
 * The banks after the move. A taken place makes room: the scenes from there on move up by one, as far as the nearest gap
 * (first the one the scene left, in the same bank); in a full bank the last one goes to the next free place. null: there
 * is no place for it.
 */
export function placed(old: Slots, { id, from, to }: Move): Slots | null {
  const slots = old.map((bank) => [...bank]);
  if (from) slots[from.bank][from.column] = null;
  if (!to) return slots;
  const bank = slots[to.bank];
  if (bank[to.column] !== null) {
    const gap = from?.bank === to.bank ? from.column : (nearestGap(bank, to.column) ?? gapByMovingLast(slots, to.bank));
    if (gap === null) return null;
    bank.splice(gap, 1);
    bank.splice(to.column, 0, null);
  }
  bank[to.column] = id;
  return slots;
}

/** The first gap after `column`, else the last one before it. */
function nearestGap(bank: (string | null)[], column: number): number | null {
  const after = bank.indexOf(null, column);
  const gap = after < 0 ? bank.lastIndexOf(null, column) : after;
  return gap < 0 ? null : gap;
}

/** The last scene of the full bank `n` goes to the next bank with room: its column, free now (null: no bank has room). */
function gapByMovingLast(slots: (string | null)[][], n: number): number | null {
  const next = [...slots.slice(n + 1), ...slots.slice(0, n)].find((bank) => bank.includes(null));
  if (!next) return null;
  const last = slots[n].length - 1;
  next[next.indexOf(null)] = slots[n][last];
  return last;
}

/**
 * Where the scenes of `old` are after `move` led to `now`: each to its own place, or, as a scene may be in several places,
 * to the nearest one that has it (null: it is gone). The moving scene itself is left out.
 */
export function movedScenes(old: Slots, now: Slots, { from, to }: Move): { from: Place; to: Place | null }[] {
  const free = placesOf(now).filter((place) => !samePlace(place, to));
  return placesOf(old)
    .filter((place) => !samePlace(place, from))
    .map(({ id, ...place }) => {
      const nearest = free.filter((each) => each.id === id).sort((a, b) => distance(a, place) - distance(b, place))[0];
      if (!nearest) return { from: place, to: null };
      free.splice(free.indexOf(nearest), 1);
      return { from: place, to: { bank: nearest.bank, column: nearest.column } };
    });
}

function placesOf(slots: Slots): (Place & { id: string })[] {
  return slots.flatMap((scenes, bank) => scenes.flatMap((id, column) => (id === null ? [] : [{ id, bank, column }])));
}

/** (another bank is further than any column) */
function distance(a: Place, b: Place): number {
  return Math.abs(a.bank - b.bank) * 100 + Math.abs(a.column - b.column);
}
