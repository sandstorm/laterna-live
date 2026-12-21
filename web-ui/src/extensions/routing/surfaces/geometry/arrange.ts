import type { Section, Size } from "./section.ts";

interface Placed {
  readonly key: string;
  readonly display: Size;
}

/** The outputs beside each other from left to right on the ME's picture (`size`), pixel for pixel where they fit, else all made
 *  smaller alike; in the middle. The ME keeps its size: that is set at the ME. */
export function sideBySide(outputs: readonly Placed[], size: Size): ReadonlyMap<string, Section> {
  const width = outputs.reduce((sum, { display }) => sum + display.width, 0);
  const height = Math.max(...outputs.map(({ display }) => display.height));
  const scale = Math.min(1, size.width / width, size.height / height);
  const sections = new Map<string, Section>();
  let left = (size.width - width * scale) / 2;
  for (const { key, display } of outputs) {
    const [w, h] = [display.width * scale, display.height * scale];
    sections.set(key, { x: Math.round(left + w / 2), y: Math.round(size.height / 2), width: Math.round(w), height: Math.round(h), angle: 0 });
    left += w;
  }
  return sections;
}
