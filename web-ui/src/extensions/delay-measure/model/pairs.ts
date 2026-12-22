/** How far after its sound a picture may be (ms; below 0: before it), and the difference most likely. */
export interface Window {
  readonly least: number;
  readonly most: number;
  readonly likely: number;
}

/**
 * Each picture with the sound it belongs to: of all pairs whose difference (`seen - heard`) is within `window`, those closest to
 * the likely difference first, each picture and each sound once. What has no partner (a flash the camera missed, a cough, a
 * clap's hands going apart again) is left out. The differences, in the pictures' order.
 */
export function pairedDifferences(seen: readonly number[], heard: readonly number[], window: Window): number[] {
  const candidates = seen.flatMap((picture, s) => heard.map((sound, h) => ({ s, h, difference: picture - sound })));
  const fitting = candidates.filter(({ difference }) => difference >= window.least && difference <= window.most);
  fitting.sort((a, b) => Math.abs(a.difference - window.likely) - Math.abs(b.difference - window.likely));
  const [pictures, sounds] = [new Map<number, number>(), new Set<number>()];
  for (const { s, h, difference } of fitting) {
    if (pictures.has(s) || sounds.has(h)) continue;
    pictures.set(s, difference);
    sounds.add(h);
  }
  return [...pictures].sort(([a], [b]) => a - b).map(([, difference]) => difference);
}
