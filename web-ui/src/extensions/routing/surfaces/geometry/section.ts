/** A point on the surface, or a way across it: pixels from the top left. */
export interface Point {
  readonly x: number;
  readonly y: number;
}

/** What an output shows of a surface: its centre, its size before it is turned, degrees clockwise. */
export interface Section extends Point {
  readonly width: number;
  readonly height: number;
  readonly angle: number;
}

export interface Size {
  readonly width: number;
  readonly height: number;
}

/** A corner: at which end of the width and of the height. */
export interface Corner {
  readonly right: boolean;
  readonly bottom: boolean;
}

/** From the top left clockwise. */
export const CORNERS: readonly Corner[] = [
  { right: false, bottom: false },
  { right: true, bottom: false },
  { right: true, bottom: true },
  { right: false, bottom: true },
];

/** The shortest side of a section (as in Rust). */
const SMALLEST = 16;

/** `point` turned clockwise around 0, 0. */
export function turned({ x, y }: Point, degrees: number): Point {
  const angle = (degrees * Math.PI) / 180;
  const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
  return { x: x * cos - y * sin, y: x * sin + y * cos };
}

export function cornerAt(section: Section, { right, bottom }: Corner): Point {
  const way = turned({ x: ((right ? 1 : -1) * section.width) / 2, y: ((bottom ? 1 : -1) * section.height) / 2 }, section.angle);
  return { x: section.x + way.x, y: section.y + way.y };
}

/** The upright box around it: left, right, top, bottom. */
export function boxAround(section: Section): { left: number; right: number; top: number; bottom: number } {
  const corners = CORNERS.map((corner) => cornerAt(section, corner));
  const [xs, ys] = [corners.map(({ x }) => x), corners.map(({ y }) => y)];
  return { left: Math.min(...xs), right: Math.max(...xs), top: Math.min(...ys), bottom: Math.max(...ys) };
}

/** All of the surface that fits a display of `display`: what an output shows before it has a section of its own. */
export function wholeFor(surface: Size, display: Size): Section {
  const scale = Math.max(surface.width / display.width, surface.height / display.height);
  return { x: surface.width / 2, y: surface.height / 2, width: display.width * scale, height: display.height * scale, angle: 0 };
}

/** Its centre moved, at most to the surface's edge. */
export function movedTo(section: Section, { x, y }: Point, surface: Size): Section {
  return { ...section, x: Math.min(Math.max(x, 0), surface.width), y: Math.min(Math.max(y, 0), surface.height) };
}

/** Its `corner` pulled to `point`; the corner opposite stays, and so do its proportions. */
export function resizedTo(section: Section, corner: Corner, point: Point): Section {
  const opposite = cornerAt(section, { right: !corner.right, bottom: !corner.bottom });
  const way = turned({ x: point.x - opposite.x, y: point.y - opposite.y }, -section.angle);
  const [toRight, toBottom] = [corner.right ? way.x : -way.x, corner.bottom ? way.y : -way.y];
  const smallest = SMALLEST / Math.min(section.width, section.height);
  const scale = Math.max(toRight / section.width, toBottom / section.height, smallest);
  const [width, height] = [section.width * scale, section.height * scale];
  const toCentre = turned({ x: ((corner.right ? 1 : -1) * width) / 2, y: ((corner.bottom ? 1 : -1) * height) / 2 }, section.angle);
  return { ...section, x: opposite.x + toCentre.x, y: opposite.y + toCentre.y, width, height };
}

/** Around its centre, 0 up to 360. */
export function turnedTo(section: Section, degrees: number): Section {
  return { ...section, angle: ((degrees % 360) + 360) % 360 };
}

/** The angle at which its top points at `point`. */
export function angleTowards(section: Section, point: Point): number {
  return (Math.atan2(point.x - section.x, section.y - point.y) * 180) / Math.PI;
}

/** Whole pixels, tenths of a degree. */
export function rounded({ x, y, width, height, angle }: Section): Section {
  const degrees = Math.round(angle * 10) / 10;
  return { x: Math.round(x * 2) / 2, y: Math.round(y * 2) / 2, width: Math.round(width), height: Math.round(height), angle: degrees === 360 ? 0 : degrees };
}

/** How many of its pixels the surface has for one of the display's: over 1 the picture gets smaller, under 1 larger. */
export function pixelsPerPixel(section: Section, display: Size): number {
  return Math.max(section.width / display.width, section.height / display.height);
}
