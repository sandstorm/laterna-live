/** How loud the song is in each of `count` equal parts of it, 0..1 of its loudest. */
export function overview(peaks: Uint8Array, count: number): number[] {
  const parts = Array.from({ length: count }, (_, k) => {
    const from = Math.floor((k * peaks.length) / count);
    const part = peaks.subarray(from, Math.max(from + 1, Math.floor(((k + 1) * peaks.length) / count)));
    return part.reduce((sum, peak) => sum + peak, 0) / (part.length || 1);
  });
  const loudest = Math.max(1, ...parts);
  return parts.map((part) => part / loudest);
}
