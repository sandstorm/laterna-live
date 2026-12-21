import type { Outputs } from "../../../generated/index.ts";
import { parseDeckLink } from "../model/outputs/decklink.ts";
import { titleOf } from "../model/outputs/names.ts";
import { outputKey, type OutputRoute } from "../model/outputs/output.ts";
import { findMe } from "../model/plan/mes.ts";
import type { Plan } from "../model/plan/plan.ts";
import { findSurface, outputsOn } from "../model/plan/surfaces.ts";
import { wholeFor, type Size } from "./geometry/section.ts";
import type { ShownSection } from "./shown-section.ts";

/** Colours that tell the outputs of a surface apart: none of them red (on air), green (next) or blue (chosen). */
const COLORS = ["#ffb020", "#c58bff", "#35d6e8", "#ff8fc7", "#c6e34d", "#ff8a3d"] as const;

/** The outputs on the surface with what each shows of the ME's picture. */
export function sectionsOf(plan: Plan, info: Outputs, surface: number): ShownSection[] {
  const size = pictureOf(plan, surface);
  return outputsOn(plan, surface).map((route, k) => {
    const display = displaySize(route, info, size);
    const { name } = titleOf(route, info);
    return {
      key: outputKey(route),
      name: route.open === false ? `${name} (off)` : name,
      color: COLORS[k % COLORS.length],
      section: route.section ?? wholeFor(size, display),
      hasSection: !!route.section,
      display,
    };
  });
}

/** The colour of an output on a surface, for its section, its card and its wire; null: it is on none. */
export function outputColor(plan: Plan, route: OutputRoute): string | null {
  if (route.surface === undefined) return null;
  const k = outputsOn(plan, route.surface).findIndex((each) => outputKey(each) === outputKey(route));
  return COLORS[Math.max(0, k) % COLORS.length];
}

/** The picture of the surface's ME: its size. */
export function pictureOf(plan: Plan, surface: number): Size {
  const { width, height } = findMe(plan, findSurface(plan, surface)?.me ?? "") ?? {};
  return { width: width ?? 1920, height: height ?? 1080 };
}

/** The pixels of the output's display: as it is open, else as its mode says; an output without a size of its own (Syphon) takes
 *  what it gets. */
function displaySize(route: OutputRoute, info: Outputs, picture: Size): Size {
  const open = info.sizes.find(({ output }) => outputKey(output) === outputKey(route));
  if (open) return { width: open.size[0], height: open.size[1] };
  if (route.decklink !== undefined) return sizeOfMode(parseDeckLink(route.decklink).mode);
  if (route.syphon !== undefined) return route.section ? { width: route.section.width, height: route.section.height } : picture;
  return { width: 1920, height: 1080 };
}

function sizeOfMode(mode: string): Size {
  const height = Number(/^\d+/.exec(mode)?.[0] ?? 1080);
  return { width: Math.round((height * 16) / 9), height };
}
