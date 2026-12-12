// Reference renderer: runs a patch in headless Chrome with the original cables JavaScript
// runtime and writes PNG frames under the frame protocol (lib/protocol.ts).
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { Chrome, type Page } from "./chrome.ts";
import { paths } from "./config.ts";
import { OpSource } from "./opbuilder.ts";
import { FPS, PAGE_INIT_SCRIPT, RANDOM_TRACE_SCRIPT } from "./protocol.ts";
import { StaticServer, type Mount } from "./server.ts";

/** A public cables export: its bundled runtime is the reference for that patch. */
export type ExportCase = { kind: "export"; id: string; dir: string; entry: string; extraMounts?: Record<string, string> };
/** A generated patch, run on the current cables runtime from the git checkout. */
export type SourceCase = { kind: "source"; id: string; patch: object; ops: string[]; assetsDir?: string; frames?: number[]; /** code of ops the cables checkout lacks (patch ops), name -> code */ extraOps?: Record<string, string>; /** patch config assetPath (patch.getAssetPath) */ assetPath?: string };

/** A shader (ISF or Shadertoy) run by the WebGL2 page in conformance/shader-ref; `file` in `dir`. */
export type ShaderCase = { kind: "shader"; id: string; dir: string; file: string; frames?: number[]; params?: Record<string, unknown> };

export type ReferenceResult = {
  id: string;
  loaded: boolean;
  loadSeconds: number;
  loadFrames: number;
  /** PlayButton elements clicked after loading */
  playButtons?: number;
  frames: Record<number, string>;
  opsUsed: string[];
  build: unknown;
  errors: string[];
  bench?: BenchResult;
};

const LOAD_TIMEOUT_MS = 20000;
const STABLE_POLLS = 10;
const STALL_MS = 1000;

let opSource: OpSource | null = null;

// One Chrome for all cases of a run (each case gets its own browser context). Started on first
// use, restarted if it died; callers end the run with closeReferenceBrowser().
let chrome: Chrome | null = null;

async function browser(): Promise<Chrome> {
  if (chrome && !chrome.alive) chrome = null;
  chrome ??= await Chrome.launch();
  return chrome;
}

export async function closeReferenceBrowser() {
  await chrome?.close();
  chrome = null;
}

export type BenchResult = { cpuMs: number[]; totalMs: number[]; ops: number; loadMs: number; renderer: string };

export async function renderReference(c: ExportCase | SourceCase | ShaderCase, outDir: string, width: number, height: number, frames: number[], bench?: { frames: number; warmup: number; noDraw?: boolean }): Promise<ReferenceResult> {
  mkdirSync(outDir, { recursive: true });
  const mounts: Mount[] = [{ prefix: "/static", dir: paths.static }];
  let entry: string;
  if (c.kind === "shader") {
    mounts.push({ prefix: "/shaderref", dir: paths.shaderRef }, { prefix: "/case", dir: c.dir });
    entry = `/shaderref/index.html?file=${encodeURIComponent(c.file)}&w=${width}&h=${height}`;
  } else if (c.kind === "export") {
    mounts.push({ prefix: "/patch", dir: c.dir });
    for (const [prefix, rel] of Object.entries(c.extraMounts ?? {})) mounts.push({ prefix: "/patch/" + prefix, dir: resolve(c.dir, rel) });
    entry = "/patch/" + c.entry;
  } else {
    mounts.push({ prefix: "/cables", dir: paths.cablesSrc }, { prefix: "/shared", dir: paths.cablesShared }, { prefix: "/glm", dir: paths.glMatrixSrc });
    if (c.assetsDir) mounts.push({ prefix: "/assets", dir: c.assetsDir });
    entry = "/static/runtime_src.html";
  }

  const server = new StaticServer(mounts);
  const base = await server.start();
  const started = Date.now();
  const result: ReferenceResult = { id: c.id, loaded: false, loadSeconds: 0, loadFrames: 0, frames: {}, opsUsed: [], build: null, errors: [] };
  let opened: Page | null = null;
  try {
    const page = (opened = await (await browser()).newPage(width, height));
    await page.addInitScript(PAGE_INIT_SCRIPT);
    // Debugging aid: CONF_TRACE_RANDOM=1 records every Math.random draw, grouped into runs by caller,
    // and prints the runs (draw index, count, caller) after the last frame. Slow; use with --only.
    if (process.env.CONF_TRACE_RANDOM) await page.addInitScript(RANDOM_TRACE_SCRIPT);
    await page.goto(base + entry);

    if (c.kind === "source") {
      await waitFor(() => page.eval<boolean>("!!window.__runtimeReady"), "cables runtime did not load");
      opSource ??= new OpSource(paths.cablesSrc);
      // like the cables corelib build (webpack.config.corelibs.js): exports are assigned to CABLES,
      // or to the upper-cased prefix for "<ns>_<name>" libs (cgl_copytexture -> CGL)
      await page.call(`async (libs) => {
        for (const l of libs) {
          const name = l.split("/")[3], parts = name.split("_");
          const ns = parts.length > 1 ? parts.slice(0, -1).join(".").toUpperCase() : "CABLES";
          try {
            const m = await import(l);
            let target = window;
            for (const k of ns.split(".")) target = target[k] = target[k] || {};
            for (const k of Object.keys(m)) if (k !== "default") target[k] = m[k];
          } catch (e) { console.error("corelib " + name + ": " + e); }
        }
      }`, opSource.corelibUrls(c.ops.filter((n) => !c.extraOps?.[n])));
      await page.eval(opSource.bundle(c.ops, c.extraOps));
      const created = Date.now();
      await page.call(`(patch, extra) => {
        CABLES.patch = new CABLES.Patch({ patch, glCanvasId: "glcanvas", glCanvasResizeToWindow: true, prefixAssetPath: "/assets/", silent: true, ...extra });
      }`, c.patch, c.assetPath === undefined ? {} : { assetPath: c.assetPath });
      result.loadSeconds = (Date.now() - created) / 1000; // patch creation only
    }

    // Assets load while the clock stands still at t=0. No frames are rendered while loading,
    // except for patches whose loaders only make progress inside frames (some glTF/texture
    // ops): if loading stalls, frames at t=0 are run and counted in `loadFrames`.
    let stable = 0;
    let lastProgress = -1;
    let lastChange = Date.now();
    while (Date.now() - started < LOAD_TIMEOUT_MS && stable < STABLE_POLLS) {
      const progress = await page.eval<number>("window.__conf.progress()");
      stable = progress >= 1 ? stable + 1 : 0;
      if (progress !== lastProgress) { lastProgress = progress; lastChange = Date.now(); }
      if (progress < 1 && Date.now() - lastChange > STALL_MS) {
        await page.eval("window.__conf.step(0)");
        result.loadFrames++;
      }
      await sleep(30);
    }
    result.loaded = stable >= STABLE_POLLS;
    // Ops.Html.Utils.PlayButton holds the patch until it is clicked: the reference presses play
    // (the native PlayButton behaves as clicked from the start)
    result.playButtons = await page.eval<number>(`(() => { const b = [...document.querySelectorAll(".playButton")]; b.forEach((e) => e.click()); return b.length; })()`);
    if (c.kind === "export") result.loadSeconds = (Date.now() - started) / 1000;

    await page.eval("window.__conf.startFrames()");
    if (bench) {
      const loadMs = result.loadSeconds * 1000;
      // Diagnostic: measure the patch graph alone, without draw calls (same switch as the native --no-draw).
      if (bench.noDraw) await page.eval("CGL.Mesh.prototype.render = function () {}");
      const r = await page.eval<Omit<BenchResult, "loadMs" | "renderer">>(`window.__conf.bench(${bench.frames}, ${bench.warmup})`);
      const renderer = await page.eval<string>(`(() => { const gl = window.__conf.patch().cgl.gl; const d = gl.getExtension("WEBGL_debug_renderer_info"); return d ? gl.getParameter(d.UNMASKED_RENDERER_WEBGL) : ""; })()`);
      result.bench = { ...r, loadMs, renderer };
    }
    const last = bench ? 0 : Math.max(...frames);
    for (let k = 1; k <= last; k++) {
      await page.eval(`window.__conf.step(${(k * 1000) / FPS})`);
      if (frames.includes(k)) {
        const url = await page.eval<string | null>("window.__conf.capture()");
        const png = url ? Buffer.from(url.split(",", 2)[1] ?? "", "base64") : null;
        if (png && png.length > 0) {
          const name = frameName(k);
          writeFileSync(join(outDir, name), png);
          result.frames[k] = name;
        } else if (url) {
          // a 0x0 canvas gives "data:," (e.g. the patch never started)
          result.errors.push(`frame ${k}: empty capture (canvas has no size)`);
        }
      }
    }
    // Debugging aid: CONF_DEBUG_EVAL="<js expression>" prints its value after the last frame.
    if (process.env.CONF_DEBUG_EVAL) console.log("debug:", JSON.stringify(await page.eval(process.env.CONF_DEBUG_EVAL)));
    if (process.env.CONF_TRACE_RANDOM) console.log((await page.eval<string>("window.__confRandomTrace()")));
    result.opsUsed = await page.eval<string[]>("window.__conf.opsUsed()");
    result.build = await page.eval("window.CABLES && CABLES.build ? CABLES.build : null");
    if (c.kind === "export") {
      const json = await page.eval<string | null>("window.__conf.patchJson()");
      if (json) writeFileSync(join(outDir, "patch.json"), json);
      else {
        // exports that load the patch from a file: new CABLES.Patch({ patchFile: "js/<name>.json" })
        const file = await page.eval<string | null>("(window.__conf.patch() && window.__conf.patch().config.patchFile) || null");
        const src = file ? join(c.dir, decodeURIComponent(file.replace(/^\.?\//, "").split("?")[0])) : null;
        if (src && existsSync(src)) copyFileSync(src, join(outDir, "patch.json"));
        else result.errors.push(`no patch JSON (exportedPatch missing, patchFile: ${file})`);
      }
    } else if (c.kind === "source") {
      writeFileSync(join(outDir, "patch.json"), JSON.stringify(c.patch));
    }
    result.errors = [...result.errors, ...(await page.eval<string[]>("window.__conf.errors")), ...page.log];
  } catch (e) {
    result.errors.push(String(e));
  } finally {
    // A page that doesn't close in time (hung script, lost GPU) takes the browser with it; the next case starts a new one.
    const closed = opened && (await Promise.race([opened.close().then(() => true, () => false), sleep(5000).then(() => false)]));
    if (!closed) await closeReferenceBrowser();
    await server.stop();
  }
  writeFileSync(join(outDir, "meta.json"), JSON.stringify(result, null, 1));
  return result;
}

export const frameName = (k: number) => `frame_${String(k).padStart(4, "0")}.png`;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function waitFor(cond: () => Promise<boolean>, message: string, ms = 20000) {
  const t0 = Date.now();
  while (!(await cond())) {
    if (Date.now() - t0 > ms) throw new Error(message);
    await sleep(50);
  }
}
