// Renders reference frames with the original cables runtime in headless Chrome.
//   node conformance/reference.ts [--suite ops|corpus|challenges|shaders] [--only <id>[,<id>...]] [--force]
//
// A case is skipped when its reference is still current: meta.json stores a fingerprint of the
// inputs that affect the frames (the case, pinned runtime commits, Chrome version, assets by name
// and size, HARNESS_VERSION). Editing the harness code does NOT invalidate references: bump
// HARNESS_VERSION when a harness change alters what gets rendered. --force renders anyway.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { parseArgs } from "node:util";
import { paths } from "./lib/config.ts";
import { DEFAULT_FRAMES, DEFAULT_HEIGHT, DEFAULT_WIDTH } from "./lib/protocol.ts";
import { closeReferenceBrowser, renderReference, type ExportCase, type ShaderCase, type SourceCase } from "./lib/reference.ts";
import { SUITES, suiteCases, type Suite } from "./lib/suites.ts";
import { OpSource } from "./lib/opbuilder.ts";

const { values: args } = parseArgs({ options: { suite: { type: "string", multiple: true }, only: { type: "string" }, force: { type: "boolean", default: false } } });
const suites = (args.suite ?? [...SUITES]) as Suite[];

const sha = (...parts: (string | Buffer)[]) => parts.reduce((h, p) => h.update(p).update("\0"), createHash("sha256")).digest("hex");
const gitHead = (dir: string) => spawnSync("git", ["-C", dir, "rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim();
/** Name and size of every file below `dir` (cheap; mtimes change on every re-fetch). */
const treeStamp = (dir: string) =>
  !existsSync(dir) ? "" : (readdirSync(dir, { recursive: true }) as string[]).sort().map((f) => {
    const s = statSync(join(dir, f));
    return s.isFile() ? `${f}:${s.size}` : "";
  }).join("\n");
/** treeStamp of only the files a patch names (file name, raw or URL-encoded, in its JSON): adding an asset to
 *  the shared op-case folder then only re-renders the cases that use it */
const usedStamp = (dir: string, patchJson: string) =>
  treeStamp(dir).split("\n").filter((l) => {
    const name = basename(l.slice(0, l.lastIndexOf(":")));
    return name && (patchJson.includes(name) || patchJson.includes(encodeURIComponent(name)));
  }).join("\n");

/** Bump when a change in lib/ (reference.ts, chrome.ts, protocol.ts, server.ts, opbuilder.ts) changes the frames. */
const HARNESS_VERSION = 4; // 2: cables' uuids no longer draw from the seeded Math.random; 3: nor do its random textures; 4: virtual timers
const KEY_SCHEME = 3; // 3: assets of source cases stamped by use (usedStamp)

// Inputs shared by all cases: runtime commits, browser, harness version.
const shared = sha(
  gitHead(paths.cablesSrc), gitHead(paths.cablesShared), gitHead(paths.glMatrixSrc),
  spawnSync(process.env.CHROME ?? "google-chrome", ["--version"], { encoding: "utf8" }).stdout.trim(),
  `harness ${HARNESS_VERSION}`, treeStamp(paths.static),
);

let ops: OpSource | null = null;
function opCodeOf(c: SourceCase, name: string): string {
  if (c.extraOps?.[name]) return c.extraOps[name];
  ops ??= new OpSource(paths.cablesSrc);
  try { return ops.opCode(name); } catch { return ""; }
}

const PLAY_BUTTON = "Ops.Html.Utils.PlayButton";

/** Every file below `dir` by name and content. */
const contentStamp = (dir: string) =>
  !existsSync(dir) ? "" : sha(...(readdirSync(dir, { recursive: true }) as string[]).sort().flatMap((f) => (statSync(join(dir, f)).isFile() ? [f, readFileSync(join(dir, f))] : [])));

/** `dir`: the case's reference folder; an export's op list is only known from its last render */
function fingerprint(c: ExportCase | SourceCase | ShaderCase, frames: number[], dir: string): string {
  const sizes = `${DEFAULT_WIDTH}x${DEFAULT_HEIGHT} ${frames.join(",")}`;
  // a shader: its folder (shader, pictures, case.json) and the reference page
  if (c.kind === "shader") return sha(shared, sizes, c.file, contentStamp(c.dir), contentStamp(paths.shaderRef));
  // the reference clicks PlayButtons after loading: only patches that have one depend on it
  let usedOps: string[] = c.kind === "source" ? c.ops : [];
  if (c.kind === "export") try { usedOps = JSON.parse(readFileSync(join(dir, "meta.json"), "utf8")).opsUsed ?? []; } catch {}
  const play = usedOps.includes(PLAY_BUTTON) ? ["play button clicked"] : [];
  if (c.kind === "source") {
    const parts = [shared, sizes, JSON.stringify(c.patch), JSON.stringify(c.ops), c.assetsDir ? usedStamp(c.assetsDir, JSON.stringify(c.patch)) : ""];
    if (c.extraOps && Object.keys(c.extraOps).length) parts.push(JSON.stringify(c.extraOps)); // patch op code
    // the patch config's assetPath only shows in ops that call patch.getAssetPath()
    if (c.assetPath !== undefined && c.ops.some((n) => opCodeOf(c, n).includes("getAssetPath"))) parts.push(`assetPath ${c.assetPath}`);
    return sha(...parts, ...play);
  }
  return sha(shared, sizes, gitHead(c.dir), c.entry, JSON.stringify(c.extraMounts ?? {}), ...play);
}

function upToDate(dir: string, key: string): boolean {
  try {
    const file = join(dir, "meta.json");
    const meta = JSON.parse(readFileSync(file, "utf8"));
    const complete = meta.loaded && Object.values(meta.frames as Record<string, string>).every((f) => existsSync(join(dir, f)));
    // References from an older key scheme (2: the harness source was hashed; 3: all assets) are adopted once
    // instead of rendering everything again.
    if (complete && meta.keyScheme !== KEY_SCHEME) {
      writeFileSync(file, JSON.stringify({ ...meta, inputKey: key, keyScheme: KEY_SCHEME }, null, 1));
      return true;
    }
    return complete && meta.inputKey === key;
  } catch {
    return false;
  }
}

let cached = 0;
for (const suite of suites) {
  for (const c of suiteCases(suite)) {
    if (args.only && !args.only.split(",").includes(c.id)) continue;
    const frames = (c.kind !== "export" && c.frames) || DEFAULT_FRAMES;
    const dir = join(paths.out, "reference", suite, c.id);
    const key = fingerprint(c, frames, dir);
    if (!args.force && upToDate(dir, key)) {
      cached++;
      continue;
    }
    const r = await renderReference(c, dir, DEFAULT_WIDTH, DEFAULT_HEIGHT, frames);
    writeFileSync(join(dir, "meta.json"), JSON.stringify({ ...r, inputKey: key, keyScheme: KEY_SCHEME }, null, 1));
    const status = r.loaded && Object.keys(r.frames).length === frames.length ? "ok  " : "FAIL";
    console.log(`${status} ${suite}/${c.id}  ${Object.keys(r.frames).length} frames, ${new Set(r.opsUsed).size} op types, ${r.errors.length} messages, ${r.loadSeconds.toFixed(1)}s`);
  }
}
if (cached) console.log(`${cached} cases up to date, not rendered again (--force renders them)`);
await closeReferenceBrowser();
