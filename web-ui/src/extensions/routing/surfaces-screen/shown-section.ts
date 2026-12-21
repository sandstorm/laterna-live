import type { Section, Size } from "./geometry/section.ts";

/** An output on the surface. */
export interface ShownSection {
  /** the output's */
  readonly key: string;
  readonly name: string;
  readonly color: string;
  readonly section: Section;
  /** its own: all of the surface is shown while it has none */
  readonly hasSection: boolean;
  /** the pixels of its display */
  readonly display: Size;
}
