// What Operate shows: the grid, or the arrange mode (all banks of the ME at once); and when either is built again.

/** arrange is shown instead of the grid */
export let arranging = false;
/** Switches between the grid and arrange. */
export function toggleArrange(): void {
  arranging = !arranging;
}

/** what the grid (or arrange) was last built from: built again only when that changes */
let builtFrom = "";
/** Whether `from` differs from what it was last built from. */
export function needsBuild(from: string): boolean {
  return from !== builtFrom;
}
/** It was built from `from`. */
export function built(from: string): void {
  builtFrom = from;
}
/** the next state builds the grid (or arrange) again */
export function rebuild(): void {
  builtFrom = "";
}
