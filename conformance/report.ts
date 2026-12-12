// Compares native frames against references and writes out/report/{results.json,index.html}.
//   node conformance/report.ts [--force]
// A frame whose reference and native PNG are unchanged since the last report keeps its scores and
// images (keyed by the PNG hashes in results.json); --force compares everything again.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { join, relative } from "node:path";
import { cases as opCaseDefs } from "./cases/index.ts";
import { combine, compareImages, diffImage, PIXEL_TOLERANCE, THRESHOLDS, type FrameScore, type Verdict } from "./lib/compare.ts";
import { paths } from "./lib/config.ts";
import { decodePng, encodePng } from "./lib/png.ts";
import { DEFAULT_FRAMES } from "./lib/protocol.ts";
import { frameName } from "./lib/reference.ts";
import { corpusEntries, SUITES, suiteCases, type Suite } from "./lib/suites.ts";

/** Editor-only ops: they draw nothing in an exported patch, so they do not count against coverage. */
const isEditorOnly = (op: string) => op.startsWith("Ops.Ui.");

type CaseResult = {
  suite: Suite;
  id: string;
  opsUsed: string[];
  unsupported: string[];
  verdict: Verdict;
  frames: (FrameScore & { frame: number; ref: string; native: string | null; diff: string | null; refHash?: string; nativeHash?: string; refFlat?: boolean })[];
  nativeSeconds: number | null;
  nativeError: string | null;
  referenceErrors: string[];
};

const { values: args } = parseArgs({ options: { force: { type: "boolean", default: false } } });
const reportDir = join(paths.out, "report");
// the previous report: frames to reuse, by suite/id/frame
const previous = new Map<string, CaseResult["frames"][number]>();
if (!args.force) {
  try {
    for (const c of JSON.parse(readFileSync(join(reportDir, "results.json"), "utf8")).cases as CaseResult[])
      for (const f of c.frames) if (f.refHash) previous.set(`${c.suite}/${c.id}/${f.frame}`, f);
  } catch { /* no usable previous report */ }
}
if (args.force) rmSync(reportDir, { recursive: true, force: true });
mkdirSync(reportDir, { recursive: true });
const hash = (b: Buffer) => createHash("sha1").update(b).digest("hex");
let reused = 0, compared = 0;
const supportedFile = join(paths.out, "native", "supported-ops.json");
const supported = new Set<string>(existsSync(supportedFile) ? JSON.parse(readFileSync(supportedFile, "utf8")) : []);
const readJson = (f: string) => (existsSync(f) ? JSON.parse(readFileSync(f, "utf8")) : null);

const results: CaseResult[] = [];
for (const suite of SUITES) {
  let list;
  try { list = suiteCases(suite); } catch (e) { console.log(`skip suite ${suite}: ${(e as Error).message}`); continue; }
  for (const c of list) {
    const refDir = join(paths.out, "reference", suite, c.id);
    const natDir = join(paths.out, "native", suite, c.id);
    const meta = readJson(join(refDir, "meta.json"));
    if (!meta) continue;
    const run = readJson(join(natDir, "run.json"));
    const natReport = readJson(join(natDir, "report.json"));
    const opsUsed: string[] = [...new Set<string>(meta.opsUsed)].sort();
    const unsupported = opsUsed.filter((o) => !supported.has(o) && !isEditorOnly(o));
    const frames: CaseResult["frames"] = [];
    let allFlat = true; // every reference frame is one colour
    for (const k of Object.keys(meta.frames ?? {}).map(Number).sort((a, b) => a - b)) {
      const refFile = join(refDir, frameName(k));
      const natFile = join(natDir, frameName(k));
      if (!existsSync(refFile)) continue;
      // The report folder is self-contained: frames are copied in (re-compressed).
      const imgDir = join(reportDir, "img", suite, c.id);
      mkdirSync(imgDir, { recursive: true });
      const refBytes = readFileSync(refFile);
      const natBytes = existsSync(natFile) ? readFileSync(natFile) : null;
      const refHash = hash(refBytes), nativeHash = natBytes ? hash(natBytes) : undefined;
      const refOut = join(imgDir, "ref_" + frameName(k));
      const natOut = join(imgDir, "native_" + frameName(k));
      const diffOut = join(imgDir, "diff_" + frameName(k));
      const prev = previous.get(`${suite}/${c.id}/${k}`);
      if (prev && prev.refHash === refHash && prev.nativeHash === nativeHash && prev.refFlat !== undefined && [prev.ref, prev.native, prev.diff].every((f) => !f || existsSync(join(reportDir, f)))) {
        if (!prev.refFlat) allFlat = false;
        frames.push(prev);
        reused++;
        continue;
      }
      compared++;
      const ref = decodePng(refBytes);
      const refFlat = isFlat(ref);
      if (!refFlat) allFlat = false;
      writeFileSync(refOut, encodePng(ref));
      if (!natBytes) {
        rmSync(natOut, { force: true });
        rmSync(diffOut, { force: true });
        frames.push({ frame: k, ref: rel(refOut), native: null, diff: null, ssim: 0, meanAbsDiff: 255, badPixels: 1, verdict: "missing", refHash, refFlat });
        continue;
      }
      const nat = decodePng(natBytes);
      const score = compareImages(ref, nat);
      writeFileSync(natOut, encodePng(nat));
      const sameSize = ref.width === nat.width && ref.height === nat.height;
      if (sameSize) writeFileSync(diffOut, encodePng(diffImage(ref, nat)));
      else rmSync(diffOut, { force: true });
      frames.push({ frame: k, ref: rel(refOut), native: rel(natOut), diff: sameSize ? rel(diffOut) : null, ...score, refHash, nativeHash, refFlat });
    }
    results.push({
      suite, id: c.id, opsUsed, unsupported,
      // a whole patch whose reference shows one flat colour tests nothing (waits for a click, a
      // webcam, a library the reference lacks...): "blank", not a match. Op cases may be flat on purpose.
      verdict: !frames.length ? "missing" : suite !== "ops" && allFlat ? "blank" : combine(frames.map((f) => f.verdict)),
      frames,
      nativeSeconds: run?.seconds ?? null,
      nativeError: run && run.exitCode !== 0 ? (run.stderr || run.signal || "failed").trim().split("\n").slice(-3).join("\n") : natReport?.errors?.join("\n") || null,
      // (the shader page looks for optional files of the case folder: case.json, a .vs, pictures; a 404 there is no error)
      referenceErrors: meta.errors.filter((e: string) => !e.includes("favicon.ico") && !(suite === "shaders" && /^http 404: .*\/case\//.test(e))),
    });
  }
}

// images of cases that are gone
for (const suite of SUITES) {
  const dir = join(reportDir, "img", suite);
  if (!existsSync(dir)) continue;
  for (const id of readdirSync(dir)) if (!results.some((r) => r.suite === suite && r.id === id)) rmSync(join(dir, id), { recursive: true, force: true });
}
console.log(`${compared} frames compared, ${reused} unchanged since the last report${reused ? " (--force compares them again)" : ""}`);

function rel(file: string) {
  return relative(reportDir, file);
}

// Per-op status from the generated op cases: an op is verified when every case covering it matches.
const opStatus = new Map<string, Verdict[]>();
for (const def of opCaseDefs) {
  const r = results.find((x) => x.suite === "ops" && x.id === def.id);
  for (const op of def.covers) opStatus.set(op, [...(opStatus.get(op) ?? []), r?.verdict ?? "missing"]);
}

// Op usage across the corpus.
const corpusUse = new Map<string, number>();
for (const r of results.filter((x) => x.suite !== "ops")) for (const op of r.opsUsed) corpusUse.set(op, (corpusUse.get(op) ?? 0) + 1);

const count = (suite: Suite, v: Verdict) => results.filter((r) => r.suite === suite && r.verdict === v).length;
const summary = Object.fromEntries(SUITES.map((s) => [s, {
  cases: results.filter((r) => r.suite === s).length,
  match: count(s, "match"), close: count(s, "close"), differ: count(s, "differ"), missing: count(s, "missing"), blank: count(s, "blank"),
  fullOpCoverage: results.filter((r) => r.suite === s && r.unsupported.length === 0).length,
}]));
const corpusOps = [...corpusUse.keys()].filter((o) => !isEditorOnly(o));
const opCoverage = {
  supportedOpTypes: supported.size,
  corpusOpTypes: corpusOps.length,
  corpusOpTypesSupported: corpusOps.filter((o) => supported.has(o)).length,
};

writeFileSync(join(reportDir, "results.json"), JSON.stringify({ generated: new Date().toISOString(), thresholds: { ...THRESHOLDS, pixelTolerance: PIXEL_TOLERANCE }, summary, opCoverage, ops: Object.fromEntries([...opStatus].map(([k, v]) => [k, combine(v)])), cases: results }, null, 1));
writeFileSync(join(reportDir, "index.html"), html());

for (const s of SUITES) {
  const x = summary[s];
  console.log(`${s.padEnd(7)} ${x.cases} cases: ${x.match} match, ${x.close} close, ${x.differ} differ, ${x.missing} missing, ${x.blank} blank; ${x.fullOpCoverage} with every op supported`);
}
console.log(`corpus op types supported: ${opCoverage.corpusOpTypesSupported}/${opCoverage.corpusOpTypes}`);
console.log("report: " + join(reportDir, "index.html"));

/** every pixel has the same colour */
function isFlat(img: { data: Uint8Array }): boolean {
  const d = img.data;
  for (let i = 4; i < d.length; i += 4) if (d[i] !== d[0] || d[i + 1] !== d[1] || d[i + 2] !== d[2] || d[i + 3] !== d[3]) return false;
  return true;
}

// ---------------------------------------------------------------------------------------------

function html(): string {
  const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
  const badge = (v: Verdict) => `<span class="badge ${v}">${v}</span>`;
  const pct = (x: number) => (x * 100).toFixed(x < 0.01 ? 2 : 1) + "%";
  const corpusMeta = Object.fromEntries(corpusEntries().map((e) => [e.id, e]));

  const caseBlock = (r: CaseResult) => {
    const src = r.suite === "corpus" ? corpusMeta[r.id] : null;
    const frames = r.frames.map((f) => `
      <div class="frame">
        <div class="trio">
          <figure><img loading="lazy" src="${f.ref}"><figcaption>reference</figcaption></figure>
          <figure>${f.native ? `<img loading="lazy" src="${f.native}">` : `<div class="none">no frame</div>`}<figcaption>native</figcaption></figure>
          <figure>${f.diff ? `<img loading="lazy" src="${f.diff}">` : `<div class="none"></div>`}<figcaption>difference</figcaption></figure>
        </div>
        <div class="metrics">frame ${f.frame} (t = ${(f.frame / 60).toFixed(2)} s) ${badge(f.verdict)}
          SSIM ${f.ssim.toFixed(3)} · pixels off ${pct(f.badPixels)} · mean diff ${f.meanAbsDiff.toFixed(1)}</div>
      </div>`).join("");
    return `
    <details class="case" id="${r.suite}-${r.id}">
      <summary>${badge(r.verdict)} <b>${esc(r.id)}</b>
        <span class="muted">${r.opsUsed.length} op types${r.unsupported.length ? `, <span class="warn">${r.unsupported.length} unsupported</span>` : ", all supported"}${r.nativeSeconds != null ? `, native ${r.nativeSeconds.toFixed(2)} s` : ""}</span></summary>
      ${src ? `<p class="muted">Source: <a href="${src.repo}/tree/${src.commit}/${src.path}">${esc(src.repo.replace("https://github.com/", ""))}/${esc(src.path)}</a> @ ${src.commit.slice(0, 8)}${src.note ? " · " + esc(src.note) : ""}</p>` : ""}
      ${r.nativeError ? `<pre class="err">${esc(r.nativeError)}</pre>` : ""}
      ${r.unsupported.length ? `<p><b>Unsupported:</b> ${r.unsupported.map((o) => `<code>${esc(o)}</code>`).join(" ")}</p>` : ""}
      <p class="muted"><b>Ops:</b> ${r.opsUsed.map((o) => `<code class="${supported.has(o) ? "ok" : isEditorOnly(o) ? "ui" : "no"}">${esc(o)}</code>`).join(" ")}</p>
      ${frames}
    </details>`;
  };

  const opRows = [...new Set([...opStatus.keys(), ...corpusUse.keys()])].sort().map((op) => {
    const st = opStatus.get(op);
    return `<tr><td><code>${esc(op)}</code></td><td>${isEditorOnly(op) ? '<span class="muted">editor only</span>' : supported.has(op) ? "yes" : '<span class="warn">no</span>'}</td>
      <td>${st ? badge(combine(st)) : '<span class="muted">no op case</span>'}</td><td>${corpusUse.get(op) ?? 0}</td></tr>`;
  }).join("");

  const suiteSection = (s: Suite, title: string, blurb: string) => {
    const x = summary[s];
    return `<section><h2>${title}</h2><p class="muted">${blurb}</p>
      <div class="tiles">
        <div class="tile"><b>${x.cases}</b>cases</div>
        <div class="tile match"><b>${x.match}</b>match</div>
        <div class="tile close"><b>${x.close}</b>close</div>
        <div class="tile differ"><b>${x.differ}</b>differ</div>
        <div class="tile missing"><b>${x.missing}</b>missing</div>
        <div class="tile blank"><b>${x.blank}</b>blank</div>
        <div class="tile"><b>${x.fullOpCoverage}</b>all ops supported</div>
      </div>
      ${results.filter((r) => r.suite === s).map(caseBlock).join("")}</section>`;
  };

  return `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>cables native conformance</title>
<style>
  :root { --bg:#fafafa; --fg:#1d1d1f; --muted:#6e6e73; --line:#e3e3e6; --match:#1f8a4c; --close:#b07d00; --differ:#c4372b; --missing:#7a7a80; --blank:#444; }
  @media (prefers-color-scheme: dark) { :root { --bg:#141416; --fg:#ececef; --muted:#9a9aa2; --line:#2c2c31; } }
  body { font: 15px/1.5 system-ui, sans-serif; background: var(--bg); color: var(--fg); margin: 0 auto; max-width: 1100px; padding: 24px 16px 64px; }
  h1 { font-size: 24px; margin: 0 0 4px; } h2 { font-size: 19px; margin: 36px 0 4px; }
  .muted { color: var(--muted); } .warn { color: var(--differ); }
  code { font-size: 12.5px; padding: 1px 5px; border-radius: 4px; background: rgba(127,127,127,.12); }
  code.ok { background: rgba(31,138,76,.15); } code.no { background: rgba(196,55,43,.15); } code.ui { opacity: .6; }
  .tiles { display: flex; flex-wrap: wrap; gap: 8px; margin: 12px 0 16px; }
  .tile { border: 1px solid var(--line); border-radius: 8px; padding: 8px 14px; min-width: 70px; color: var(--muted); font-size: 13px; }
  .tile b { display: block; font-size: 22px; color: var(--fg); }
  .tile.match b { color: var(--match); } .tile.close b { color: var(--close); } .tile.differ b { color: var(--differ); } .tile.missing b { color: var(--missing); }
  .badge { display: inline-block; min-width: 54px; text-align: center; font-size: 12px; font-weight: 600; color: #fff; border-radius: 10px; padding: 0 8px; }
  .badge.match { background: var(--match); } .badge.close { background: var(--close); } .badge.differ { background: var(--differ); } .badge.missing { background: var(--missing); } .badge.blank { background: var(--blank); } .tile.blank b { color: var(--blank); }
  details.case { border-top: 1px solid var(--line); padding: 8px 0; } details.case summary { cursor: pointer; }
  .trio { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; margin-top: 10px; }
  figure { margin: 0; } figure img, .none { width: 100%; aspect-ratio: 16/9; display: block; border-radius: 4px; background: #000; object-fit: contain; }
  figcaption { font-size: 12px; color: var(--muted); }
  .metrics { font-size: 13px; margin: 4px 0 8px; }
  pre.err { white-space: pre-wrap; font-size: 12px; background: rgba(196,55,43,.08); padding: 8px; border-radius: 6px; }
  table { border-collapse: collapse; width: 100%; font-size: 14px; } td, th { text-align: left; padding: 4px 8px; border-bottom: 1px solid var(--line); }
  @media (max-width: 640px) { .trio { grid-template-columns: 1fr; } }
</style></head><body>
<h1>cables native conformance</h1>
<p class="muted">Generated ${new Date().toISOString().slice(0, 16).replace("T", " ")} UTC. A frame <b>matches</b> at SSIM ≥ ${THRESHOLDS.match.ssim} with at most ${pct(THRESHOLDS.match.badPixels)} of pixels off by more than ${PIXEL_TOLERANCE}/255; <b>close</b> at SSIM ≥ ${THRESHOLDS.close.ssim} and at most ${pct(THRESHOLDS.close.badPixels)}. A case takes its worst frame.</p>
<div class="tiles">
  <div class="tile"><b>${opCoverage.supportedOpTypes}</b>op types in the native player</div>
  <div class="tile"><b>${opCoverage.corpusOpTypesSupported}/${opCoverage.corpusOpTypes}</b>corpus op types supported</div>
</div>
${suiteSection("ops", "Op cases", "Small generated patches, one feature at a time, rendered by the current cables runtime from git.")}
${suiteSection("corpus", "Public patches", "Real exports from public GitHub repositories, each rendered by the cables runtime it was exported with.")}
${suiteSection("challenges", "Monthly challenges", "Public cables.gl patches tagged monthlychallenge (made with current cables), rendered by the current cables runtime from git.")}
<section><h2>Ops</h2><p class="muted">Every op type seen in the op cases or the corpus.</p>
<table><tr><th>Op</th><th>Native</th><th>Op cases</th><th>Corpus patches</th></tr>${opRows}</table></section>
</body></html>`;
}
