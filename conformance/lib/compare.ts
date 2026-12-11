// Image comparison between a reference frame and a native frame.
//
// Two different rasterizers (Chrome's ANGLE vs. the native GL driver) never agree to the last
// pixel along edges, so the verdict combines a structural measure (SSIM) with the share of
// pixels that differ by more than a small tolerance.
import type { Image } from "./png.ts";

export type Verdict = "match" | "close" | "differ" | "missing" | "blank";

export type FrameScore = {
  ssim: number;          // mean SSIM of luma over 8x8 blocks, 1 = identical
  meanAbsDiff: number;   // mean absolute difference per RGB channel, 0..255
  badPixels: number;     // share of pixels whose largest channel difference exceeds PIXEL_TOLERANCE, 0..1
  verdict: Verdict;
};

export const PIXEL_TOLERANCE = 24;
export const THRESHOLDS = {
  match: { ssim: 0.98, badPixels: 0.005 },
  close: { ssim: 0.9, badPixels: 0.05 },
};

export function compareImages(ref: Image, test: Image): FrameScore {
  if (ref.width !== test.width || ref.height !== test.height) {
    return { ssim: 0, meanAbsDiff: 255, badPixels: 1, verdict: "differ" };
  }
  const n = ref.width * ref.height;
  let sumAbs = 0, bad = 0;
  for (let i = 0; i < n; i++) {
    let worst = 0;
    for (let c = 0; c < 3; c++) {
      const d = Math.abs(ref.data[i * 4 + c] - test.data[i * 4 + c]);
      sumAbs += d;
      if (d > worst) worst = d;
    }
    if (worst > PIXEL_TOLERANCE) bad++;
  }
  const ssim = blockSsim(luma(ref), luma(test), ref.width, ref.height);
  const badPixels = bad / n;
  return { ssim, meanAbsDiff: sumAbs / (n * 3), badPixels, verdict: verdictFor(ssim, badPixels) };
}

export function verdictFor(ssim: number, badPixels: number): Verdict {
  if (ssim >= THRESHOLDS.match.ssim && badPixels <= THRESHOLDS.match.badPixels) return "match";
  if (ssim >= THRESHOLDS.close.ssim && badPixels <= THRESHOLDS.close.badPixels) return "close";
  return "differ";
}

/** Worst verdict wins. */
export function combine(verdicts: Verdict[]): Verdict {
  const order: Verdict[] = ["missing", "blank", "differ", "close", "match"];
  for (const v of order) if (verdicts.includes(v)) return v;
  return "missing";
}

function luma(img: Image): Float32Array {
  const out = new Float32Array(img.width * img.height);
  for (let i = 0; i < out.length; i++) {
    out[i] = 0.299 * img.data[i * 4] + 0.587 * img.data[i * 4 + 1] + 0.114 * img.data[i * 4 + 2];
  }
  return out;
}

function blockSsim(a: Float32Array, b: Float32Array, w: number, h: number, block = 8): number {
  const C1 = (0.01 * 255) ** 2, C2 = (0.03 * 255) ** 2;
  let total = 0, count = 0;
  for (let by = 0; by + block <= h; by += block) {
    for (let bx = 0; bx + block <= w; bx += block) {
      let ma = 0, mb = 0;
      for (let y = 0; y < block; y++) for (let x = 0; x < block; x++) {
        const i = (by + y) * w + bx + x;
        ma += a[i]; mb += b[i];
      }
      const m = block * block;
      ma /= m; mb /= m;
      let va = 0, vb = 0, cov = 0;
      for (let y = 0; y < block; y++) for (let x = 0; x < block; x++) {
        const i = (by + y) * w + bx + x;
        va += (a[i] - ma) ** 2; vb += (b[i] - mb) ** 2; cov += (a[i] - ma) * (b[i] - mb);
      }
      va /= m - 1; vb /= m - 1; cov /= m - 1;
      total += ((2 * ma * mb + C1) * (2 * cov + C2)) / ((ma * ma + mb * mb + C1) * (va + vb + C2));
      count++;
    }
  }
  return count ? total / count : 1;
}

/** Heat map of per-pixel differences: black = equal, red = beyond tolerance, yellow = large. */
export function diffImage(ref: Image, test: Image): Image {
  const data = new Uint8Array(ref.width * ref.height * 4);
  for (let i = 0; i < ref.width * ref.height; i++) {
    let worst = 0;
    for (let c = 0; c < 3; c++) worst = Math.max(worst, Math.abs(ref.data[i * 4 + c] - (test.data[i * 4 + c] ?? 0)));
    const t = Math.min(1, worst / 128);
    data[i * 4] = worst > PIXEL_TOLERANCE ? 255 : Math.round(worst * 4);
    data[i * 4 + 1] = worst > PIXEL_TOLERANCE ? Math.round(255 * t * t) : 0;
    data[i * 4 + 2] = 0;
    data[i * 4 + 3] = 255;
  }
  return { width: ref.width, height: ref.height, data };
}
