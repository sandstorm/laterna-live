// What Operate shows: the grid, or the arrange mode (all layers of the ME at once); and when either is built again.

export let arranging = false;
export function toggleArrange() {
  arranging = !arranging;
}

/** the last build's key (built again only when it changes) */
let built = "";
export const needsBuild = (key) => key !== built;
export function builtFor(key) {
  built = key;
}
/** the next state builds the grid (or arrange) again */
export function rebuild() {
  built = "";
}
