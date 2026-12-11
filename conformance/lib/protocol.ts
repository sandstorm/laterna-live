// The frame protocol shared by the reference renderer and every native player.
// PROTOCOL.md describes it in prose; keep the two in sync.

export const DEFAULT_WIDTH = 640;
export const DEFAULT_HEIGHT = 360;
export const FPS = 60;
/** Frames to capture. Frame k is rendered at patch time k / FPS seconds. */
export const DEFAULT_FRAMES = [1, 30, 60, 120];

/** Math.random replacement: LCG (Numerical Recipes constants), seed 1234567. */
export const RANDOM_SEED = 1234567;
// seed of the generator that fills cables' random textures (fresh for each texture); engine.rs RANDOM_TEXTURE_SEED
export const RANDOM_TEXTURE_SEED = 2345678;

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

  // cables' internal ids (helper.uuid: "xxxxxxxx-...".replace(/[xy]/g, () => Math.random() ...), drawn by
  // every Mesh, Texture, Geometry, Anim, loading task...) use a generator of their own, so Math.random
  // only sees what ops draw and the native player does not have to model cables' internals.
  let idSeed = 7654321 >>> 0;
  const idRandom = () => { idSeed = (Math.imul(idSeed, 1664525) + 1013904223) >>> 0; return idSeed / 4294967296; };
  const UUID_TEMPLATE = "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx";
  const replace = String.prototype.replace;
  String.prototype.replace = function (pattern, replacement) {
    if (typeof replacement === "function" && this.length === 36 && String(this) === UUID_TEMPLATE) {
      const opRandom = Math.random;
      Math.random = idRandom;
      try { return replace.call(this, pattern, replacement); } finally { Math.random = opRandom; }
    }
    return replace.call(this, pattern, replacement);
  };

  // cables' random textures (Texture.getRandomTexture / getRandomFloatTexture: 256*256*3 Math.random draws
  // on first bind) are filled from a fresh generator of their own, so their content does not depend
  // on how many numbers ops drew before. Installed lazily: export bundles bring their own CGL.
  const hookRandomTextures = () => {
    const T = window.CGL && window.CGL.Texture;
    if (!T || T.__confHooked || typeof T.getDefaultTextureData !== "function") return;
    const orig = T.getDefaultTextureData;
    T.getDefaultTextureData = function (name, ...rest) {
      if (!String(name).startsWith("random")) return orig.call(this, name, ...rest);
      let texSeed = ${RANDOM_TEXTURE_SEED} >>> 0;
      const opRandom = Math.random;
      Math.random = () => { texSeed = (Math.imul(texSeed, 1664525) + 1013904223) >>> 0; return texSeed / 4294967296; };
      try { return orig.call(this, name, ...rest); } finally { Math.random = opRandom; }
    };
    T.__confHooked = true;
  };

  const getContext = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, attrs) {
    if (String(type).startsWith("webgl")) attrs = { ...(attrs || {}), preserveDrawingBuffer: true, antialias: false };
    return getContext.call(this, type, attrs);
  };

  window.__conf = {
    errors: [],
    step(ms) {
      vt = vtBase + ms; eps = 0;
      hookRandomTextures();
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

/**
 * Debugging aid (CONF_TRACE_RANDOM=1, reference side only): wraps the seeded Math.random and
 * records which code draws, in order. Consecutive draws from the same caller form one run;
 * a uuid shows up as a run of 31 from helper.uuid. Not part of the protocol.
 */
export const RANDOM_TRACE_SCRIPT = String.raw`
(() => {
  const seeded = Math.random;
  const runs = [];
  let n = 0;
  Math.random = () => {
    const stack = (new Error().stack || "").split("\n").slice(2, 7).map((l) => l.trim().replace(/\(?https?:\/\/[^/]+\//, "(")).join(" < ");
    const last = runs[runs.length - 1];
    if (last && last.stack === stack) last.count++;
    else runs.push({ at: n, count: 1, stack });
    n++;
    return seeded();
  };
  window.__confRandomTrace = () => "random draws: " + n + "\n" + runs.map((r) => "  @" + r.at + " x" + r.count + "  " + r.stack).join("\n");
})();
`;
