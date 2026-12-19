// What Operate shows: the grid, or the arrange mode (all banks of the ME at once); and when either is built again.

export let arranging = false;
export function toggleArrange(): void {
  arranging = !arranging;
}

/** what the grid (or arrange) was last built from: built again only when that changes */
let builtFrom = "";
export function needsBuild(from: string): boolean {
  return from !== builtFrom;
}
export function built(from: string): void {
  builtFrom = from;
}
/** the next state builds the grid (or arrange) again */
export function rebuild(): void {
  builtFrom = "";
}
