import { boxAround, movedTo, type Point, type Section, type Size } from "./section.ts";

/** Lines things snap to: upright ones (their x) and level ones (their y). */
export interface Lines {
  readonly x: readonly number[];
  readonly y: readonly number[];
}

export interface Snapped<T> {
  readonly to: T;
  /** The lines it lies on now, to show them. */
  readonly on: Lines;
}

/** How near a turn has to be to an eighth of a circle (degrees). */
const NEAR_DEGREES = 3;

/** The surface's edges and middle, and the edges of the other sections. */
export function linesOf(surface: Size, others: readonly Section[]): Lines {
  const boxes = others.map(boxAround);
  return {
    x: [0, surface.width / 2, surface.width, ...boxes.flatMap(({ left, right }) => [left, right])],
    y: [0, surface.height / 2, surface.height, ...boxes.flatMap(({ top, bottom }) => [top, bottom])],
  };
}

/** Moves the section so that an edge of the box around it, or its middle, lies on a line at most `near` away. */
export function snapMoved(section: Section, lines: Lines, { surface, near }: { surface: Size; near: number }): Snapped<Section> {
  const { left, right, top, bottom } = boxAround(section);
  const x = nearest([left, section.x, right], lines.x, near);
  const y = nearest([top, section.y, bottom], lines.y, near);
  const to = movedTo(section, { x: section.x + (x?.by ?? 0), y: section.y + (y?.by ?? 0) }, surface);
  return { to, on: { x: x ? [x.line] : [], y: y ? [y.line] : [] } };
}

/** A corner being pulled, onto the nearest line. (The proportions stay, so it follows one line only.) */
export function snapPoint(point: Point, lines: Lines, near: number): Snapped<Point> {
  const x = nearest([point.x], lines.x, near);
  const y = nearest([point.y], lines.y, near);
  if (x && (!y || Math.abs(x.by) <= Math.abs(y.by))) return { to: { ...point, x: x.line }, on: { x: [x.line], y: [] } };
  if (y) return { to: { ...point, y: y.line }, on: { x: [], y: [y.line] } };
  return { to: point, on: { x: [], y: [] } };
}

/** To an eighth of a circle, when it is near one. */
export function snapAngle(degrees: number): number {
  const eighth = Math.round(degrees / 45) * 45;
  return Math.abs(degrees - eighth) <= NEAR_DEGREES ? eighth : degrees;
}

function nearest(places: readonly number[], lines: readonly number[], near: number): { line: number; by: number } | null {
  let best: { line: number; by: number } | null = null;
  for (const line of lines) {
    for (const place of places) {
      const by = line - place;
      if (Math.abs(by) <= near && (!best || Math.abs(by) < Math.abs(best.by))) best = { line, by };
    }
  }
  return best;
}
