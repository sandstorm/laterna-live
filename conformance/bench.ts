// Frame-time benchmark: original cables runtime (Chrome) vs native player, same patches.
//   node conformance/bench.ts [--frames 300] [--warmup 60] [--sizes 100,500,2000] [--render path]
//
// Cases: generated stress patches (cases/stress.ts) plus every corpus patch whose ops the
// player fully supports. Per frame it records CPU time (patch graph + GL calls issued) and
// total time (CPU + waiting for the GPU to finish the frame).
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { STRESS_SIZES, stressPatch } from "./cases/stress.ts";
import { paths } from "./lib/config.ts";
import { DEFAULT_HEIGHT, DEFAULT_WIDTH } from "./lib/protocol.ts";
import { closeReferenceBrowser, renderReference, type BenchResult, type ExportCase, type SourceCase } from "./lib/reference.ts";
import { corpusCases } from "./lib/suites.ts";

const { values: args } = parseArgs({
  options: { frames: { type: "string", default: "300" }, warmup: { type: "string", default: "60" }, sizes: { type: "string" }, render: { type: "string" }, "no-draw": { type: "boolean", default: false } },
});
const frames = Number(args.frames), warmup = Number(args.warmup);
const sizes = args.sizes ? args.sizes.split(",").map(Number) : STRESS_SIZES;
const renderer = args.render ?? paths.render;
if (!existsSync(renderer)) throw new Error(`laterna-render not found: ${renderer} (run: mise run laterna:build)`);
const supported = new Set<string>(JSON.parse(spawnSync(renderer, ["list-ops"], { encoding: "utf8" }).stdout));

const cases: (ExportCase | SourceCase)[] = sizes.map((n) => {
  const patch = stressPatch(n) as { ops: { objName: string }[] };
  return { kind: "source", id: `stress-${n}`, patch, ops: patch.ops.map((o) => o.objName) };
});
try {
  for (const c of corpusCases()) {
    const meta = join(paths.out, "reference", "corpus", c.id, "meta.json");
    if (!existsSync(meta)) continue;
    const used: string[] = JSON.parse(readFileSync(meta, "utf8")).opsUsed;
    if (used.every((o) => supported.has(o) || o.startsWith("Ops.Ui."))) cases.push(c);
  }
} catch { /* corpus not fetched */ }

type Stats = { median: number; p95: number; mean: number };
const stats = (xs: number[]): Stats => {
  const s = [...xs].sort((a, b) => a - b);
  const q = (p: number) => s[Math.min(s.length - 1, Math.floor(p * s.length))];
  return { median: q(0.5), p95: q(0.95), mean: xs.reduce((a, b) => a + b, 0) / xs.length };
};

const rows: any[] = [];
for (const c of cases) {
  const dir = join(paths.out, "bench", c.id);
  mkdirSync(dir, { recursive: true });
  const ref = await renderReference(c, dir, DEFAULT_WIDTH, DEFAULT_HEIGHT, [], { frames, warmup, noDraw: args["no-draw"] });
  if (!ref.bench) {
    console.log(`FAIL ${c.id}: reference did not run (${ref.errors.slice(0, 2).join("; ")})`);
    continue;
  }
  writeFileSync(join(dir, "reference.json"), JSON.stringify(ref.bench));
  const patchFile = join(dir, "patch.json");
  const nativeFile = join(dir, "native.json");
  const t0 = performance.now();
  const run = spawnSync(renderer, ["bench", "--patch", patchFile, "--out", nativeFile, "--width", String(DEFAULT_WIDTH), "--height", String(DEFAULT_HEIGHT), "--frames", String(frames), "--warmup", String(warmup), ...(args["no-draw"] ? ["--no-draw"] : [])], { encoding: "utf8" });
  if (run.status !== 0) {
    console.log(`FAIL ${c.id}: native: ${run.stderr.trim()}`);
    continue;
  }
  const nat = JSON.parse(readFileSync(nativeFile, "utf8")) as BenchResult & { unsupportedOps: string[] };
  const row = {
    id: c.id,
    ops: ref.bench.ops,
    reference: { cpu: stats(ref.bench.cpuMs), total: stats(ref.bench.totalMs), loadMs: ref.bench.loadMs, renderer: ref.bench.renderer },
    native: { cpu: stats(nat.cpuMs), total: stats(nat.totalMs), loadMs: nat.loadMs, renderer: nat.renderer, unsupportedOps: nat.unsupportedOps },
    nativeProcessSeconds: (performance.now() - t0) / 1000,
  };
  rows.push(row);
  const f = (x: number) => x.toFixed(2).padStart(7);
  console.log(`${c.id.padEnd(22)} ${String(row.ops).padStart(6)} ops | cpu median ${f(row.reference.cpu.median)} -> ${f(row.native.cpu.median)} ms (${(row.reference.cpu.median / row.native.cpu.median).toFixed(1)}x) | total median ${f(row.reference.total.median)} -> ${f(row.native.total.median)} ms (${(row.reference.total.median / row.native.total.median).toFixed(1)}x)`);
}

const out = { generated: new Date().toISOString(), noDraw: args["no-draw"], frames, warmup, width: DEFAULT_WIDTH, height: DEFAULT_HEIGHT, cases: rows };
const name = args["no-draw"] ? "results-no-draw" : "results";
writeFileSync(join(paths.out, "bench", name + ".json"), JSON.stringify(out, null, 1));
writeFileSync(join(paths.out, "bench", name + ".html"), html(out));
console.log("bench report: " + join(paths.out, "bench", name + ".html"));

function html(o: typeof out): string {
  const f = (x: number) => x.toFixed(2);
  const sp = (a: number, b: number) => `<b>${(a / b).toFixed(1)}×</b>`;
  const body = o.cases.map((r) => `<tr><td>${r.id}</td><td>${r.ops}</td>
    <td>${f(r.reference.cpu.median)} / ${f(r.reference.cpu.p95)}</td><td>${f(r.native.cpu.median)} / ${f(r.native.cpu.p95)}</td><td>${sp(r.reference.cpu.median, r.native.cpu.median)}</td>
    <td>${f(r.reference.total.median)} / ${f(r.reference.total.p95)}</td><td>${f(r.native.total.median)} / ${f(r.native.total.p95)}</td><td>${sp(r.reference.total.median, r.native.total.median)}</td>
    <td>${f(r.reference.loadMs)}</td><td>${f(r.native.loadMs)}</td></tr>`).join("");
  const renderers = [...new Set(o.cases.flatMap((r) => [`reference: ${r.reference.renderer}`, `native: ${r.native.renderer}`]))].join("<br>");
  return `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Laterna Live benchmark</title>
<style>body{font:15px/1.5 system-ui,sans-serif;max-width:1100px;margin:0 auto;padding:24px 16px}table{border-collapse:collapse;width:100%;font-size:14px}
td,th{padding:5px 8px;border-bottom:1px solid #ddd;text-align:right}td:first-child,th:first-child{text-align:left}.muted{color:#777}</style></head><body>
<h1>Laterna Live benchmark${o.noDraw ? " (patch graph only, no draw calls)" : ""}</h1>
<p class="muted">${o.frames} frames after ${o.warmup} warm-up frames, ${o.width}×${o.height}, frames rendered back to back. Times in ms per frame, median / 95th percentile.
CPU = running the patch and issuing GL calls; total = CPU plus waiting for the GPU (glFinish). Load = creating the patch.<br>${renderers}</p>
<table><tr><th>Patch</th><th>Ops</th><th>JS CPU</th><th>Native CPU</th><th>Speedup</th><th>JS total</th><th>Native total</th><th>Speedup</th><th>JS load</th><th>Native load</th></tr>${body}</table>
</body></html>`;
}
await closeReferenceBrowser();
