// What Operate shows: the grid, or the setup mode (all layers of the ME at once); and when either is built again.

export let setup = false;
export function toggleSetup() {
  setup = !setup;
}

/** the last build's key (built again only when it changes) */
let built = "";
export const needsBuild = (key) => key !== built;
export function builtFor(key) {
  built = key;
}
/** the next state builds the grid (or setup) again */
export function rebuild() {
  built = "";
}
