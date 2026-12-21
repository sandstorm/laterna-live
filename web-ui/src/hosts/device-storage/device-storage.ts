/** What this device keeps under `key` (null: nothing, or it keeps nothing at all). */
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
  } catch {
    // (a private window: nothing is kept)
  }
}
