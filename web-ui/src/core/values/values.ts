/** A colour: red, green, blue, alpha, 0..1 each. */
export type Color = [number, number, number, number];

export function clamp01(x: number): number {
  return Math.min(1, Math.max(0, x));
}

/** A colour as #rrggbb. */
export function toHex(color: readonly number[] | null | undefined): string {
  const channel = (k: number) =>
    Math.round(clamp01(color?.[k] ?? 0) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${channel(0)}${channel(1)}${channel(2)}`;
}

/** #rrggbb as a colour. */
export function fromHex(hex: string, alpha = 1): Color {
  const channel = (at: number) => parseInt(hex.slice(at, at + 2), 16) / 255;
  return [channel(1), channel(3), channel(5), alpha];
}

/** Dark text reads better on the colour than white. */
export function isLight(color: readonly number[]): boolean {
  return 0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2] > 0.55;
}

export function percent(x: number): string {
  return `${Math.round(x * 100)} %`;
}

/** A value with as many decimals as it needs to show. */
export function formatValue(value: number): string {
  const size = Math.abs(value);
  return value.toFixed(size >= 100 ? 0 : size >= 10 ? 1 : 2);
}
