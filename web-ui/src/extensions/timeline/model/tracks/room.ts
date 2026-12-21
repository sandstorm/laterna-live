/** What lies on a track for a while: a clip, a song. */
export interface Piece {
  readonly id: number;
  readonly start: number;
  readonly length: number;
}

/** How a kind of piece is cut: what is left of it from a moment on, and until one. */
export interface Cut<T extends Piece> {
  startingAt(piece: T, start: number): T;
  endingAt(piece: T, end: number): T;
}

/** Pieces that overlap by no more than this (seconds) do not: moments are sums, and those are rounded (the show allows a little
 *  more, track.rs). */
export const ROUNDING = 1e-7;
/** What is left of a piece and shorter than this (seconds) goes with the rest. */
export const NOTHING = 0.001;

export function endOf({ start, length }: { readonly start: number; readonly length: number }): number {
  return start + length;
}

/** `pieces` with `placed` among them, in order. Those in its place make room: they are trimmed, split, or gone. `taken`: the
 *  numbers in use, those given here too. */
export function makingRoom<T extends Piece>(pieces: readonly T[], placed: T, cut: Cut<T>, taken: Set<number>): T[] {
  return [...pieces.flatMap((piece) => besides(piece, placed, cut, taken)), placed].sort((a, b) => a.start - b.start);
}

/** A number none of `taken` has; `like`: always the same one for the same number and `taken`. */
export function freeId(taken: ReadonlySet<number>, like?: number): number {
  let id = like === undefined ? Math.floor(Math.random() * 0xffffffff) : (Math.imul(like, 2654435761) + 1) >>> 0;
  while (taken.has(id)) id = (id + 1) >>> 0;
  return id;
}

/** What is left of `piece` when `placed` is put on its track: all, one end, both (the second is a piece of its own), or nothing. */
function besides<T extends Piece>(piece: T, placed: Piece, cut: Cut<T>, taken: Set<number>): T[] {
  if (endOf(piece) <= placed.start + ROUNDING || piece.start >= endOf(placed) - ROUNDING) return [piece];
  const before = placed.start - piece.start > NOTHING ? [cut.endingAt(piece, placed.start)] : [];
  if (endOf(piece) - endOf(placed) <= NOTHING) return before;
  const after = cut.startingAt(piece, endOf(placed));
  if (!before.length) return [after];
  const id = freeId(taken, piece.id);
  taken.add(id);
  return [...before, { ...after, id }];
}
