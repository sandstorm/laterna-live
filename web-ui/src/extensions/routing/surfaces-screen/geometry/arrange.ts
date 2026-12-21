import { boxAround, type Section, type Size } from "./section.ts";

/** A surface of another size, and the sections on it, by their outputs. */
export interface Arrangement {
  readonly size: Size;
  readonly sections: ReadonlyMap<string, Section>;
}

interface Placed {
  readonly key: string;
  readonly section: Section;
  readonly display: Size;
}

/** (video has even sizes) */
function even(pixels: number): number {
  return pixels + (pixels % 2);
}

/** The outputs beside each other from left to right, pixel for pixel. */
export function sideBySide(outputs: readonly Placed[]): Arrangement {
  const height = Math.max(...outputs.map(({ display }) => display.height));
  const sections = new Map<string, Section>();
  let left = 0;
  for (const { key, display } of outputs) {
    sections.set(key, { x: left + display.width / 2, y: height / 2, ...display, angle: 0 });
    left += display.width;
  }
  return { size: { width: left, height }, sections };
}

/** The surface just as large as its sections need it; they stay as they are to each other. */
export function fitted(outputs: readonly Placed[]): Arrangement {
  const boxes = outputs.map(({ section }) => boxAround(section));
  // (a turned corner may reach a little beyond a whole pixel)
  const [left, top] = [Math.floor(Math.min(...boxes.map((box) => box.left)) + 0.01), Math.floor(Math.min(...boxes.map((box) => box.top)) + 0.01)];
  const [right, bottom] = [Math.ceil(Math.max(...boxes.map((box) => box.right)) - 0.01), Math.ceil(Math.max(...boxes.map((box) => box.bottom)) - 0.01)];
  return {
    size: { width: even(right - left), height: even(bottom - top) },
    sections: new Map(outputs.map(({ key, section }) => [key, { ...section, x: section.x - left, y: section.y - top }])),
  };
}
