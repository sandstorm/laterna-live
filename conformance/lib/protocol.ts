// The frame protocol shared by the reference renderer and every native player.
// PROTOCOL.md describes it in prose; keep the two in sync.

export const DEFAULT_WIDTH = 640;
export const DEFAULT_HEIGHT = 360;
export const FPS = 60;
/** Frames to capture. Frame k is rendered at patch time k / FPS seconds. */
export const DEFAULT_FRAMES = [1, 30, 60, 120];

/** Math.random replacement: LCG (Numerical Recipes constants), seed 1234567. */
export const RANDOM_SEED = 1234567;

/**
 * Installed in the page before any cables code runs:
 *  - a virtual clock (performance.now, Date.now, requestAnimationFrame) advanced only by __conf.step()
 *  - seeded Math.random
 *  - preserveDrawingBuffer on WebGL contexts, so the canvas can be read after a frame
 */
export const PAGE_INIT_SCRIPT = String.raw`
(() => {
  const realNow = performance.now.bind(performance); // for benchmarks only
  const vtBase = 10000;            // a zero clock looks like "never started" to some ops
  let vt = vtBase;
  let eps = 0;                     // strictly increasing within a frame; some ops divide by durations
  const raf = [];
  performance.now = () => vt + (eps += 0.0001);
  Date.now = () => 1700000000000 + vt;
  window.requestAnimationFrame = (cb) => { raf.push(cb); return raf.length; };
  window.cancelAnimationFrame = () => {};

  let seed = ${RANDOM_SEED} >>> 0;
  Math.random = () => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return seed / 4294967296; };

  const getContext = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, attrs) {
    if (String(type).startsWith("webgl")) attrs = { ...(attrs || {}), preserveDrawingBuffer: true, antialias: false };
    return getContext.call(this, type, attrs);
  };

  window.__conf = {
    errors: [],
    step(ms) {
      vt = vtBase + ms; eps = 0;
      for (const cb of raf.splice(0)) {
        try { cb(vt); } catch (e) { window.__conf.errors.push(String((e && e.stack) || e)); }
      }
    },
    patch() {
      if (!window.CABLES) return null;
      return CABLES.patch || (CABLES.patches && Object.values(CABLES.patches)[0]) || null;
    },
    progress() {
      const p = this.patch();
      if (!p) return -1;
      try { return p.loading && p.loading.getProgress ? p.loading.getProgress() : 1; } catch (e) { return 1; }
    },
    capture() {
      const p = this.patch();
      const c = (p && p.cgl && p.cgl.canvas) || document.querySelector("canvas");
      return c ? c.toDataURL("image/png") : null;
    },
    opsUsed() {
      const p = this.patch();
      return p ? p.ops.map((o) => o.objName) : [];
    },
    /** Benchmark: render frames back to back, timing each on the real clock. */
    bench(frames, warmup) {
      const p = this.patch();
      const gl = p && p.cgl && p.cgl.gl;
      const cpuMs = [], totalMs = [];
      for (let k = 1; k <= warmup + frames; k++) {
        const t0 = realNow();
        this.step((k * 1000) / ${FPS});
        const t1 = realNow();
        if (gl) gl.finish();
        const t2 = realNow();
        if (k > warmup) { cpuMs.push(t1 - t0); totalMs.push(t2 - t0); }
      }
      return { cpuMs, totalMs, ops: p ? p.ops.length : 0 };
    },
    patchJson() {
      if (window.CABLES && CABLES.exportedPatch) return JSON.stringify(CABLES.exportedPatch);
      return null;
    },
  };
  window.addEventListener("error", (e) => window.__conf.errors.push(String(e.message)));
})();
`;
