/** Minutes, seconds and tenths. */
export function timeText(seconds: number): string {
  const tenths = Math.floor(seconds * 10 + 0.01);
  return `${Math.floor(tenths / 600)}:${((tenths % 600) / 10).toFixed(1).padStart(4, "0")}`;
}
