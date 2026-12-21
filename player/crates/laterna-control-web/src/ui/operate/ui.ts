// What this page itself holds, all in one place: which mode it is in, what is open, and what was changed here that the
// show does not have yet (changes.ts). Everything else on the page is drawn from the show's state (link.ts).
// Not in here: a gesture while it lasts (a finger, a drag, a held fader), which stays with the code that follows it.

/** a value changed here, on its way to the show (changes.ts) */
export interface Change {
  value: unknown;
  /** when it was changed (ms) */
  at: number;
  /** it replaced a change that was still on its way: the show passes through that one first */
  again: boolean;
}

/** "live": the grid; "edit": arrange, all banks of the ME at once; "timelines" */
export type Screen = "live" | "edit" | "timelines";

export const ui = {
  screen: "live" as Screen,
  /** the timeline that is open (its scene; kept on this device), the clip selected in it, its scale, and whether edges
   *  attract what is dragged */
  timeline: kept("cn-timeline"),
  clip: null as number | null,
  pixelsPerSecond: 20,
  snaps: true,
  /** the strip's ⚙ is open: the settings can be changed */
  settingsOpen: false,
  /** RESET was tapped once: a second tap resets (for a few seconds) */
  resetAsked: false,
  /** the failed outputs are being tried now (the button waits) */
  retrying: false,
  /** the button the open flyout belongs to */
  flyoutButton: null as HTMLElement | null,
  /** the height of the grid's scene rows, times their own (kept on this device) */
  rows: Number(kept("cn-rows")) || 1,
  /** the scene selected here last time was offered to the show (selection.ts) */
  selectionOffered: false,
  /** the changes the show does not have yet, by the value's key */
  changes: new Map<string, Change>(),
  /** what the grid (or arrange) and the strip were last built from: built again only when that changes */
  viewFrom: "",
  stripFrom: "",
};

/** What this device keeps under `key` (null: nothing, or it keeps nothing). */
export function kept(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** This device keeps `value` under `key` (null: nothing any more). */
export function keep(key: string, value: string | null): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {}
}
