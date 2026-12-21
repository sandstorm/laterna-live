import type { IdentifyRequest, Outputs } from "../../../../generated/index.ts";
import { ownTitle, titleOf } from "./names.ts";
import { outputKey, type OutputRoute } from "./output.ts";

/** Who shows the test image: all outputs, and the one whose IDENTIFY is held (its key); `grid`: the outputs on this surface show the
 *  grid over the ME's picture. */
export interface TestImages {
  readonly all: boolean;
  readonly held: string | null;
  readonly grid: number | null;
}

/** The outputs that show it. The held one flashes only among all of them: alone it is known by showing it. */
export function testImageRequests(routes: readonly OutputRoute[], info: Outputs, { all, held, grid }: TestImages): IdentifyRequest[] {
  return routes
    .filter((route) => route.open && (all || outputKey(route) === held || isOnGrid(route, grid)))
    .map((route) => ({ route, lines: [titleOf(route, info).name, connection(route, info)], flash: all && outputKey(route) === held, grid: isOnGrid(route, grid) && outputKey(route) !== held }));
}

function isOnGrid(route: OutputRoute, surface: number | null): boolean {
  return surface !== null && route.surface === surface;
}

/** Its second line: how it is connected, and for one with a name first what it calls itself. */
function connection(route: OutputRoute, info: Outputs): string {
  const own = ownTitle(route, info);
  const signal = route.decklink === undefined ? "" : ` ${route.decklink.split(":").slice(1).join(" ")}`;
  return `${route.name ? `${own.name} - ` : ""}${own.what}${signal}`;
}
