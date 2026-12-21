import type { Outputs } from "../../../generated/index.ts";
import { parseDeckLink } from "../model/outputs/decklink.ts";
import { titleOf } from "../model/outputs/names.ts";
import { outputKey, type OutputRoute } from "../model/outputs/output.ts";
import { findMe } from "../model/plan/mes.ts";
import type { Plan } from "../model/plan/plan.ts";
import { wholeFor, type Size } from "./geometry/section.ts";
import type { ShownSection } from "./shown-section.ts";

/** Colours that tell outputs apart: none of them red (on air), green (next) or blue (chosen). */
const COLORS = ["#ffb020", "#c58bff", "#35d6e8", "#ff8fc7", "#c6e34d", "#ff8a3d"] as const;

/** The outputs of `me` with what each shows of its surface. */
export function sectionsOf(plan: Plan, info: Outputs, me: string): ShownSection[] {
  const surface = surfaceOf(plan, me);
  return plan.routes
    .filter((route) => !route.multiview && route.me === me)
    .map((route, k) => {
      const display = displaySize(route, info, surface);
      const { name } = titleOf(route, info);
      return {
        key: outputKey(route),
        name: route.open === false ? `${name} (off)` : name,
        color: COLORS[k % COLORS.length],
        section: route.section ?? wholeFor(surface, display),
        hasSection: !!route.section,
        display,
      };
    });
}

/** The ME's picture. */
export function surfaceOf(plan: Plan, me: string): Size {
  const { width, height } = findMe(plan, me) ?? {};
  return { width: width ?? 1920, height: height ?? 1080 };
}

/** The pixels of the output's display: as it is open, else as its mode says; an output without a size of its own (Syphon) takes
 *  what it gets. */
function displaySize(route: OutputRoute, info: Outputs, surface: Size): Size {
  const open = info.sizes.find(({ output }) => outputKey(output) === outputKey(route));
  if (open) return { width: open.size[0], height: open.size[1] };
  if (route.decklink !== undefined) return sizeOfMode(parseDeckLink(route.decklink).mode);
  if (route.syphon !== undefined) return route.section ? { width: route.section.width, height: route.section.height } : surface;
  return { width: 1920, height: 1080 };
}

function sizeOfMode(mode: string): Size {
  const height = Number(/^\d+/.exec(mode)?.[0] ?? 1080);
  return { width: Math.round((height * 16) / 9), height };
}
