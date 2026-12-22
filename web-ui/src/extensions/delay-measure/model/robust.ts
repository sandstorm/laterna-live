/** A value measured several times, its outliers left out. */
export interface Robust {
  /** the median of those kept */
  readonly value: number;
  /** their standard deviation */
  readonly spread: number;
  readonly count: number;
  readonly dropped: number;
}

/** Makes the MAD (median absolute deviation) a standard deviation, for values spread normally. */
const MAD_TO_SIGMA = 1.4826;
/** Kept: within this many standard deviations of the median. */
const KEPT_WITHIN = 3;

export function median(values: readonly number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/** The median absolute deviation from the median, as a standard deviation. */
export function madSigma(values: readonly number[]): number {
  const centre = median(values);
  return MAD_TO_SIGMA * median(values.map((value) => Math.abs(value - centre)));
}

/**
 * `values` without outliers: those further than 3 standard deviations (of the MAD) from the median are dropped, but never one within
 * `tolerance` of it (a camera's frame steps: values that agree to a few ms have a MAD of 0). Null: none.
 */
export function robust(values: readonly number[], tolerance: number): Robust | null {
  if (!values.length) return null;
  const centre = median(values);
  const within = Math.max(KEPT_WITHIN * madSigma(values), tolerance);
  const kept = values.filter((value) => Math.abs(value - centre) <= within);
  const value = median(kept);
  const spread = Math.sqrt(kept.reduce((sum, each) => sum + (each - value) ** 2, 0) / kept.length);
  return { value, spread, count: kept.length, dropped: values.length - kept.length };
}
