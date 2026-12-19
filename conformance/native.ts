// Runs a native player over every case that has a reference.
//   node conformance/native.ts [--suite ops|corpus] [--only <id>[,<id>...]] [--render path] [--jobs n] [--force]
//
// A case is rendered again only when its inputs changed (player binary, patch, reference, size,
// frames, assets folder listing); --force renders everything. Cases run --jobs at a time
// (default: half the CPU cores).
//
// Any player works as long as it follows the CLI contract in docs/protocol.md:
//   <player> list-ops
//   <player> render --patch <file> --out <dir> --width <w> --height <h> --frames <k,k,...> [--assets <dir>] [--load-frames <n>]
//   (suite "shaders": --patch is the case's .fs / image.glsl, --params '{name: value}' from its case.json)
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { availableParallelism } from "node:os";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { paths } from "./lib/config.ts";
import { DEFAULT_FRAMES, DEFAULT_HEIGHT, DEFAULT_WIDTH } from "./lib/protocol.ts";
import { SUITES, suiteCases, type Suite } from "./lib/suites.ts";

const { values: args } = parseArgs({ options: { suite: { type: "string", multiple: true }, only: { type: "string" }, render: { type: "string" }, jobs: { type: "string" }, force: { type: "boolean", default: false } } });
const jobs = Math.max(1, Number(args.jobs) || Math.ceil(availableParallelism() / 2));
const renderer = args.render ?? paths.render;
if (!existsSync(renderer)) throw new Error(`laterna-render not found: ${renderer} (run: mise run laterna:build)`);

const listed = spawnSync(renderer, ["list-ops"], { encoding: "utf8" });
if (listed.status !== 0) throw new Error("laterna-render list-ops failed:\n" + listed.stderr);
mkdirSync(join(paths.out, "native"), { recursive: true });
writeFileSync(join(paths.out, "native", "supported-ops.json"), listed.stdout);

const rendererKey = sha(readFileSync(renderer));
type Job = { label: string; out: string; cmd: string[]; key: string };
const todo: Job[] = [];
let cached = 0;
for (const suite of (args.suite ?? [...SUITES]) as Suite[]) {
  for (const c of suiteCases(suite)) {
    if (args.only && !args.only.split(",").includes(c.id)) continue;
    const refDir = join(paths.out, "reference", suite, c.id);
    const patch = c.kind === "shader" ? join(c.dir, c.file) : join(refDir, "patch.json");
    if (!existsSync(join(refDir, "meta.json")) || !existsSync(patch)) {
      console.log(`skip ${suite}/${c.id}: no reference yet (run: mise r conformance:reference)`);
      continue;
    }
    const out = join(paths.out, "native", suite, c.id);
    // Exports size their own canvas (index.html CSS): render at whatever size the reference captured.
    const [width, height] = referenceSize(refDir) ?? [DEFAULT_WIDTH, DEFAULT_HEIGHT];
    const frames = (c.kind !== "export" && c.frames) || DEFAULT_FRAMES;
    const cmd = ["render", "--patch", patch, "--out", out, "--width", String(width), "--height", String(height), "--frames", frames.join(",")];
    if (c.kind === "shader" && c.params) cmd.push("--params", JSON.stringify(c.params));
    // frames the reference rendered at t=0 while loading stalled: the player runs them too
    const loadFrames = Number(JSON.parse(readFileSync(join(refDir, "meta.json"), "utf8")).loadFrames) || 0;
    if (loadFrames > 0) cmd.push("--load-frames", String(loadFrames));
    const assets = c.kind === "export" ? c.dir : c.kind === "source" ? c.assetsDir : undefined;
    if (assets) cmd.push("--assets", assets);
    // a shader: every file of its folder counts (pictures, a .vs)
    const inputs = c.kind === "shader" ? listing(c.dir, null) : assets ? listing(assets, c.kind === "export" ? null : readFileSync(patch, "utf8")) : "";
    const key = sha(rendererKey, readFileSync(patch), readFileSync(join(refDir, "meta.json")), cmd.slice(5).join(" "), inputs);
    if (!args.force && upToDate(out, key, frames)) {
      cached++;
      continue;
    }
    todo.push({ label: `${suite}/${c.id}`, out, cmd, key });
  }
}

await Promise.all(Array.from({ length: Math.min(jobs, todo.length) }, async () => {
  for (let j = todo.shift(); j; j = todo.shift()) await render(j);
}));
if (cached) console.log(`${cached} cases unchanged, not rendered again (--force renders them)`);

async function render({ label, out, cmd, key }: Job) {
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const t0 = performance.now();
  const run = await new Promise<{ status: number | null; signal: string | null; stdout: string; stderr: string }>((resolve) => {
    const p = spawn(renderer, cmd, { timeout: 120000 });
    let stdout = "", stderr = "";
    p.stdout.on("data", (d) => (stdout += d));
    p.stderr.on("data", (d) => (stderr += d));
    p.on("close", (status, signal) => resolve({ status, signal, stdout, stderr }));
    p.on("error", (e) => resolve({ status: -1, signal: null, stdout, stderr: stderr + String(e) }));
  });
  const seconds = (performance.now() - t0) / 1000;
  writeFileSync(join(out, "run.json"), JSON.stringify({ command: [renderer, ...cmd], exitCode: run.status, signal: run.signal, seconds, inputKey: key, stdout: run.stdout, stderr: run.stderr }, null, 1));
  console.log(`${run.status === 0 ? "ok  " : "FAIL"} ${label}  ${seconds.toFixed(2)}s${run.status === 0 ? "" : "  " + (run.stderr || run.signal || "").trim().split("\n").pop()}`);
}

function sha(...parts: (string | Buffer)[]): string {
  const h = createHash("sha256");
  for (const p of parts) h.update(p).update("\0");
  return h.digest("hex");
}

/** names, sizes and mtimes of the files under an assets folder; with a patch, only of the files it names
 *  (raw or URL-encoded), so a new asset in the shared op-case folder only re-renders the cases using it */
function listing(dir: string, patchJson: string | null): string {
  if (!existsSync(dir)) return "";
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile())
    .filter((e) => patchJson === null || patchJson.includes(e.name) || patchJson.includes(encodeURIComponent(e.name)))
    .map((e) => { const f = join(e.parentPath, e.name); const st = statSync(f); return `${f} ${st.size} ${st.mtimeMs}`; })
    .sort().join("\n");
}

/** the last render had the same inputs, succeeded and left every frame */
function upToDate(out: string, key: string, frames: number[]): boolean {
  try {
    const run = JSON.parse(readFileSync(join(out, "run.json"), "utf8"));
    return run.inputKey === key && run.exitCode === 0 && frames.every((k) => existsSync(join(out, `frame_${String(k).padStart(4, "0")}.png`)));
  } catch {
    return false;
  }
}

/** Width and height of the first reference frame (PNG IHDR), if there is one. */
function referenceSize(dir: string): [number, number] | null {
  const png = readdirSync(dir).find((f) => /^frame_\d+\.png$/.test(f));
  if (!png) return null;
  const b = readFileSync(join(dir, png));
  // signature + IHDR; anything shorter is not a usable frame
  if (b.length < 24 || b.readUInt32BE(0) !== 0x89504e47) return null;
  const size: [number, number] = [b.readUInt32BE(16), b.readUInt32BE(20)];
  return size[0] > 0 && size[1] > 0 ? size : null;
}
