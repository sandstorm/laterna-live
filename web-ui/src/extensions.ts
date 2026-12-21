import { grid } from "./extensions/grid/grid.ts";
import type { Extension } from "./hosts/extension-host/extension-host.ts";

/** What the page is made of. */
export const extensions: readonly Extension[] = [grid];
