// Which ops does the public corpus use, and which of them does the native player support?
// Reads the fetched exports (corpus/exports.json -> .corpus, `mise run corpus:fetch`) statically, without a browser:
// the patch is the object literal assigned to CABLES.exportedPatch / CABLES.exportedPatches[...] in the export's
// scripts (or the JSON named by `patchFile:` in the entry html). Old exports list ops by opId only; those are named
// through the CABLES.OPS["<opId>"]={f:...,objName:"..."} table in the same scripts. Ops inside blueprint/subpatch v2
// ops (the `subpatch_json` attachment of an Ops.Patch.P*.* op) are counted too, marked "inner".
// Nothing is evaluated: the literal is parsed by a small JS-literal reader.
//
//   node tools/corpus-ops.ts           table: per op, how many corpus patches use it and whether it is supported
//   node tools/corpus-ops.ts --json    the same as JSON (ops, unsupported ranking, per-patch coverage)
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { paths } from "../conformance/lib/config.ts";
import { corpusEntries, repoDirName, type CorpusEntry } from "../conformance/lib/suites.ts";

type OpKind = "core" | "local" | "ui";
type PatchOps = { id: string; repo: string; ops: Set<string>; inner: Set<string>; error?: string };

const { values: args } = parseArgs({ options: { json: { type: "boolean" }, render: { type: "string" } } });

// ---------- JS object-literal reader (minified export syntax: unquoted keys, '…' strings, !0/!1, void 0) ----------

class LiteralReader {
  readonly s: string;
  i: number;
  constructor(s: string, start: number) {
    this.s = s;
    this.i = start;
  }

  fail(msg: string): never {
    throw new Error(`${msg} at ${this.i}: ${JSON.stringify(this.s.slice(this.i, this.i + 40))}`);
  }
  ws() {
    while (this.i < this.s.length) {
      const c = this.s[this.i];
      if (c === " " || c === "\n" || c === "\r" || c === "\t") this.i++;
      else if (this.s.startsWith("//", this.i)) this.i = this.s.indexOf("\n", this.i) < 0 ? this.s.length : this.s.indexOf("\n", this.i);
      else if (this.s.startsWith("/*", this.i)) this.i = this.s.indexOf("*/", this.i) + 2;
      else break;
    }
  }
  value(): unknown {
    this.ws();
    const c = this.s[this.i];
    if (c === "{") return this.object();
    if (c === "[") return this.array();
    if (c === '"' || c === "'" || c === "`") return this.string();
    if (c === "!") {
      this.i++;
      const v = this.value();
      return !v;
    }
    if (c === "-" || c === "+" || c === "." || (c >= "0" && c <= "9")) return this.number();
    const word = /^[A-Za-z_$][\w$]*/.exec(this.s.slice(this.i, this.i + 64))?.[0];
    if (word === "true" || word === "false" || word === "null" || word === "undefined" || word === "NaN" || word === "Infinity") {
      this.i += word.length;
      return { true: true, false: false, null: null, undefined: undefined, NaN: NaN, Infinity: Infinity }[word];
    }
    if (word === "void") {
      this.i += 4;
      this.value();
      return undefined;
    }
    return this.fail("unexpected token");
  }
  object(): Record<string, unknown> {
    const o: Record<string, unknown> = {};
    this.i++;
    for (;;) {
      this.ws();
      if (this.s[this.i] === "}") { this.i++; return o; }
      let key: string;
      const c = this.s[this.i];
      if (c === '"' || c === "'") key = this.string();
      else {
        const m = /^[\w$]+/.exec(this.s.slice(this.i, this.i + 256));
        if (!m) this.fail("bad key");
        key = m[0];
        this.i += key.length;
      }
      this.ws();
      if (this.s[this.i] !== ":") this.fail("expected ':'");
      this.i++;
      o[key] = this.value();
      this.ws();
      if (this.s[this.i] === ",") this.i++;
      else if (this.s[this.i] !== "}") this.fail("expected ',' or '}'");
    }
  }
  array(): unknown[] {
    const a: unknown[] = [];
    this.i++;
    for (;;) {
      this.ws();
      if (this.s[this.i] === "]") { this.i++; return a; }
      a.push(this.value());
      this.ws();
      if (this.s[this.i] === ",") this.i++;
      else if (this.s[this.i] !== "]") this.fail("expected ',' or ']'");
    }
  }
  string(): string {
    const q = this.s[this.i++];
    let out = "";
    for (;;) {
      if (this.i >= this.s.length) this.fail("unterminated string");
      const c = this.s[this.i++];
      if (c === q) return out;
      if (q === "`" && c === "$" && this.s[this.i] === "{") this.fail("template expression");
      if (c !== "\\") { out += c; continue; }
      const e = this.s[this.i++];
      if (e === "n") out += "\n";
      else if (e === "t") out += "\t";
      else if (e === "r") out += "\r";
      else if (e === "b") out += "\b";
      else if (e === "f") out += "\f";
      else if (e === "v") out += "\v";
      else if (e === "0" && !/[0-9]/.test(this.s[this.i])) out += "\0";
      else if (e === "x") { out += String.fromCharCode(parseInt(this.s.slice(this.i, this.i + 2), 16)); this.i += 2; }
      else if (e === "u" && this.s[this.i] === "{") {
        const end = this.s.indexOf("}", this.i);
        out += String.fromCodePoint(parseInt(this.s.slice(this.i + 1, end), 16));
        this.i = end + 1;
      } else if (e === "u") { out += String.fromCharCode(parseInt(this.s.slice(this.i, this.i + 4), 16)); this.i += 4; }
      else if (e === "\n") { /* line continuation */ }
      else if (e === "\r") { if (this.s[this.i] === "\n") this.i++; }
      else out += e;
    }
  }
  number(): number {
    const m = /^[+-]?(0[xX][0-9a-fA-F]+|(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?|Infinity)/.exec(this.s.slice(this.i, this.i + 64));
    if (!m) this.fail("bad number");
    this.i += m[0].length;
    return Number(m[0]);
  }
}

// ---------- locating an export's patch ----------

/** Local script files of the entry html, resolved through the entry's mounts (extra_mounts override parts of the dir). */
function entryScripts(e: CorpusEntry, dir: string, html: string): string[] {
  const resolveUrl = (src: string): string => {
    const rel = src.split(/[?#]/)[0].replace(/^\.\//, "").replace(/^\//, "");
    for (const [prefix, target] of Object.entries(e.extra_mounts ?? {})) {
      if (rel.startsWith(prefix + "/")) return join(resolve(dir, target), rel.slice(prefix.length + 1));
    }
    return join(dirname(join(dir, e.entry)), rel);
  };
  return [...html.matchAll(/<script\b[^>]*\bsrc\s*=\s*["']([^"']+)["']/gi)]
    .map((m) => m[1])
    .filter((src) => !/^(https?:)?\/\//.test(src))
    .map(resolveUrl)
    .filter((f) => existsSync(f));
}

const PATCH_ASSIGN = /exportedPatch(?:es\s*(?:\[\s*["'][^"']*["']\s*\]|\.[\w$]+))?\s*=\s*\{/g;
const OP_TABLE = /CABLES\.OPS\[\s*["']([^"']+)["']\s*\]\s*=\s*\{\s*f\s*:\s*[\w$.]+\s*,\s*objName\s*:\s*["']([^"']+)["']/g;
const SUBPATCH_JSON = /subpatch_json\s*:\s*(?=["'`])/g;

type SerializedOp = { objName?: string; opId?: string };

function readExport(e: CorpusEntry): PatchOps {
  const result: PatchOps = { id: e.id, repo: e.repo, ops: new Set(), inner: new Set() };
  const dir = join(paths.corpusDir, repoDirName(e.repo), e.path);
  const htmlFile = join(dir, e.entry);
  if (!existsSync(htmlFile)) return { ...result, error: `not fetched: ${htmlFile} (run: mise run corpus:fetch)` };
  const html = readFileSync(htmlFile, "utf8");
  const scripts = entryScripts(e, dir, html).map((f) => readFileSync(f, "utf8"));

  const names = new Map<string, string>();
  for (const s of scripts) for (const m of s.matchAll(OP_TABLE)) names.set(m[1], m[2]);
  const nameOf = (op: SerializedOp) => op.objName ?? (op.opId ? names.get(op.opId) ?? `?opId:${op.opId}` : "?");

  let ops: SerializedOp[] | undefined;
  const patchFile = /patchFile\s*:\s*["']([^"']+)["']/.exec(html)?.[1];
  if (patchFile) {
    const f = join(dirname(htmlFile), patchFile);
    if (!existsSync(f)) return { ...result, error: `patchFile missing: ${patchFile}` };
    ops = (JSON.parse(readFileSync(f, "utf8")) as { ops: SerializedOp[] }).ops;
  } else {
    for (const s of scripts) {
      for (const m of s.matchAll(PATCH_ASSIGN)) {
        const lit = new LiteralReader(s, m.index + m[0].length - 1).value() as { ops?: SerializedOp[] };
        if (lit && Array.isArray(lit.ops)) { ops = lit.ops; break; }
      }
      if (ops) break;
    }
  }
  if (!ops) return { ...result, error: "no exported patch found in the entry's scripts" };
  for (const op of ops) result.ops.add(nameOf(op));

  // blueprint / subpatch v2 ops carry their inner patch as a JSON string attachment
  const pending: string[] = [];
  for (const s of scripts) for (const m of s.matchAll(SUBPATCH_JSON)) pending.push(new LiteralReader(s, m.index + m[0].length).string());
  while (pending.length) {
    const sub = JSON.parse(pending.pop()!) as { ops?: (SerializedOp & { storage?: { blueprint?: unknown } })[] };
    for (const op of sub.ops ?? []) {
      const n = nameOf(op);
      if (!result.ops.has(n)) result.inner.add(n);
    }
  }
  return result;
}

function kind(op: string): OpKind {
  if (/^Ops\.(Patch\.P[\w-]+\.|User\.|Team\.)/.test(op) || op.startsWith("?")) return "local";
  // editor-only (comments, areas, viz ops); Ops.Ui.SubPatch/PatchInput/PatchOutput do route values and count as core
  if (op.startsWith("Ops.Ui.") && !/^Ops\.Ui\.(SubPatch|PatchInput|PatchOutput)/.test(op)) return "ui";
  return "core";
}

// ---------- report ----------

const listed = spawnSync(args.render ?? paths.render, ["list-ops"], { encoding: "utf8" });
if (listed.status !== 0) throw new Error(`laterna-render list-ops failed (run: mise run laterna:build)\n${listed.stderr ?? ""}`);
const supported = new Set<string>(JSON.parse(listed.stdout));

const patches = corpusEntries().map((e) => {
  try {
    return readExport(e);
  } catch (err) {
    return { id: e.id, repo: e.repo, ops: new Set<string>(), inner: new Set<string>(), error: String(err) } as PatchOps;
  }
});

// repos: distinct source repos, since several patches of one repo tend to share their ops
type OpRow = { op: string; patches: number; repos: number; supported: boolean; kind: OpKind; innerOnly: boolean; usedBy: string[] };
const rows = new Map<string, OpRow>();
for (const p of patches) {
  for (const [set, inner] of [[p.ops, false], [p.inner, true]] as const) {
    for (const op of set) {
      const r = rows.get(op) ?? { op, patches: 0, repos: 0, supported: supported.has(op), kind: kind(op), innerOnly: true, usedBy: [] };
      if (!r.usedBy.includes(p.id)) {
        if (!patches.some((q) => q.repo === p.repo && r.usedBy.includes(q.id))) r.repos++;
        r.usedBy.push(p.id);
        r.patches++;
      }
      if (!inner) r.innerOnly = false;
      rows.set(op, r);
    }
  }
}
const byUse = (a: OpRow, b: OpRow) => b.patches - a.patches || b.repos - a.repos || a.op.localeCompare(b.op);
const all = [...rows.values()].sort(byUse);
const unsupported = all.filter((r) => !r.supported && r.kind === "core");
const coverage = patches.map((p) => {
  const used = [...p.ops, ...p.inner].filter((o) => kind(o) !== "ui");
  const missing = used.filter((o) => !supported.has(o));
  return { id: p.id, ops: used.length, supported: used.length - missing.length, missing: missing.sort(), error: p.error };
});

if (args.json) {
  console.log(JSON.stringify({ patches: patches.length, ops: all, unsupported: unsupported.map(({ op, patches, repos }) => ({ op, patches, repos })), coverage }, null, 1));
} else {
  const flag = (r: OpRow) => (r.supported ? "yes" : r.kind === "core" ? "NO" : `no (${r.kind})`) + (r.innerOnly ? " inner" : "");
  console.log(`corpus: ${patches.length} patches, ${all.length} distinct ops, ${all.filter((r) => r.supported).length} supported\n`);
  console.log("patches  repos  supported      op");
  for (const r of all) console.log(`${String(r.patches).padStart(7)}  ${String(r.repos).padStart(5)}  ${flag(r).padEnd(13)}  ${r.op}`);
  console.log("\nunsupported ops, most patches first (patches/repos; editor-only Ops.Ui.* and patch-local ops excluded):");
  unsupported.forEach((r, k) => console.log(`${String(k + 1).padStart(3)}. ${String(r.patches).padStart(2)}/${r.repos}  ${r.op}${r.innerOnly ? "  (inside subpatch ops)" : ""}  [${r.usedBy.join(", ")}]`));
  console.log("\nper patch: supported/used ops (editor-only Ops.Ui.* excluded)");
  for (const c of coverage) console.log(`  ${c.id.padEnd(28)} ${c.error ? "ERROR " + c.error : `${c.supported}/${c.ops}`}`);
}
