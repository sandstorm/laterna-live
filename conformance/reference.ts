// Renders reference frames with the original cables runtime in headless Chrome.
//   node conformance/reference.ts [--suite ops|corpus] [--only <id>] [--force]
//
// A case is skipped when its reference is still current: meta.json stores a fingerprint of
// everything that affects the frames (the case, pinned runtime commits, Chrome version, the
// harness files, assets). --force renders anyway.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { paths } from "./lib/config.ts";
import { DEFAULT_FRAMES, DEFAULT_HEIGHT, DEFAULT_WIDTH } from "./lib/protocol.ts";
import { closeReferenceBrowser, renderReference, type ExportCase, type SourceCase } from "./lib/reference.ts";
import { SUITES, suiteCases, type Suite } from "./lib/suites.ts";

const { values: args } = parseArgs({ options: { suite: { type: "string", multiple: true }, only: { type: "string" }, force: { type: "boolean", default: false } } });
const suites = (args.suite ?? [...SUITES]) as Suite[];

const sha = (...parts: (string | Buffer)[]) => parts.reduce((h, p) => h.update(p).update("\0"), createHash("sha256")).digest("hex");
const gitHead = (dir: string) => spawnSync("git", ["-C", dir, "rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim();
/** Name, size and mtime of every file below `dir` (cheap; content hashing would read every asset). */
const treeStamp = (dir: string) =>
  !existsSync(dir) ? "" : (readdirSync(dir, { recursive: true }) as string[]).sort().map((f) => {
    const s = statSync(join(dir, f));
    return s.isFile() ? `${f}:${s.size}:${s.mtimeMs}` : "";
  }).join("\n");

// Inputs shared by all cases: runtime commits, browser, and the harness code that drives it.
const harness = ["reference.ts", "chrome.ts", "protocol.ts", "server.ts", "opbuilder.ts"].map((f) => readFileSync(join(import.meta.dirname, "lib", f)));
const shared = sha(
  gitHead(paths.cablesSrc), gitHead(paths.cablesShared), gitHead(paths.glMatrixSrc),
  spawnSync(process.env.CHROME ?? "google-chrome", ["--version"], { encoding: "utf8" }).stdout.trim(),
  ...harness, treeStamp(paths.static),
);

function fingerprint(c: ExportCase | SourceCase, frames: number[]): string {
  const sizes = `${DEFAULT_WIDTH}x${DEFAULT_HEIGHT} ${frames.join(",")}`;
  if (c.kind === "source") return sha(shared, sizes, JSON.stringify(c.patch), JSON.stringify(c.ops), c.assetsDir ? treeStamp(c.assetsDir) : "");
  return sha(shared, sizes, gitHead(c.dir), c.entry, JSON.stringify(c.extraMounts ?? {}));
}

function upToDate(dir: string, key: string): boolean {
  try {
    const meta = JSON.parse(readFileSync(join(dir, "meta.json"), "utf8"));
    return meta.inputKey === key && meta.loaded && Object.values(meta.frames as Record<string, string>).every((f) => existsSync(join(dir, f)));
  } catch {
    return false;
  }
}

let cached = 0;
for (const suite of suites) {
  for (const c of suiteCases(suite)) {
    if (args.only && c.id !== args.only) continue;
    const frames = (c.kind === "source" && c.frames) || DEFAULT_FRAMES;
    const dir = join(paths.out, "reference", suite, c.id);
    const key = fingerprint(c, frames);
    if (!args.force && upToDate(dir, key)) {
      cached++;
      continue;
    }
    const r = await renderReference(c, dir, DEFAULT_WIDTH, DEFAULT_HEIGHT, frames);
    writeFileSync(join(dir, "meta.json"), JSON.stringify({ ...r, inputKey: key }, null, 1));
    const status = r.loaded && Object.keys(r.frames).length === frames.length ? "ok  " : "FAIL";
    console.log(`${status} ${suite}/${c.id}  ${Object.keys(r.frames).length} frames, ${new Set(r.opsUsed).size} op types, ${r.errors.length} messages, ${r.loadSeconds.toFixed(1)}s`);
  }
}
if (cached) console.log(`${cached} cases up to date, not rendered again (--force renders them)`);
await closeReferenceBrowser();
