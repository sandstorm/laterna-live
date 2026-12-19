// Fetches and builds the cables editor into .deps/editor; the live switcher serves it (player/crates/laterna-control-editor).
//   node tools/editor/setup.ts [--force]      (mise run editor:setup)
//
// .deps/editor is a cables_dev checkout (the root folder that cables' own build scripts expect) with
// cables, cables_ui and cables_electron cloned inside, all pinned to the same day as the cables commit the
// conformance suite uses (conformance/fetch.ts). It is separate from .deps/cables, which the reference
// harness runs from source; nothing here touches that checkout.
//
// The builds are the projects' own npm builds (lock files, `npm ci`) under the Node version cables pins
// (.nvmrc, run through mise), with Electron's binary download skipped: the editor runs in a browser page.
// A build stamp (the pinned commits) makes later runs skip work that is already done.
import { spawnSync, type SpawnSyncOptions } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = new URL("../..", import.meta.url).pathname;
export const editorDir = join(root, ".deps", "editor");

/** Same day as conformance/fetch.ts's cables commit (2026-12-09). */
export const EDITOR_DEPS = [
  { dir: ".", repo: "https://github.com/cables-gl/cables_dev", commit: "761a8d77d209d7618a192dedc5ba3672deb2980e" },
  { dir: "cables", repo: "https://github.com/cables-gl/cables", commit: "42f64f6cefcc20d954ff7456457c9b68c7527967" },
  { dir: "cables_ui", repo: "https://github.com/cables-gl/cables_ui", commit: "99a82872c278c614de8b63119cbc3698212ec7e8" },
  { dir: "cables_electron", repo: "https://github.com/cables-gl/cables_electron", commit: "9f06ac1402bf0faa8b149c59c3e445275a47dda7" },
];

function run(cmd: string, args: string[], opts: SpawnSyncOptions = {}) {
  console.log(`$ ${cmd} ${args.join(" ")}${opts.cwd ? `   (in ${opts.cwd})` : ""}`);
  const r = spawnSync(cmd, args, { stdio: "inherit", ...opts });
  if (r.status !== 0) throw new Error(`${cmd} ${args.join(" ")} failed (${r.status})`);
}

function checkout(dest: string, repo: string, commit: string) {
  if (existsSync(join(dest, ".git"))) {
    const head = spawnSync("git", ["-C", dest, "rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim();
    if (head === commit) return console.log(`up to date  ${dest}`);
  } else {
    mkdirSync(dest, { recursive: true });
    run("git", ["init", "-q", dest]);
    run("git", ["-C", dest, "remote", "add", "origin", repo]);
  }
  run("git", ["-C", dest, "fetch", "-q", "--depth", "1", "origin", commit]);
  run("git", ["-C", dest, "checkout", "-q", "FETCH_HEAD"]);
}

function main() {
  const force = process.argv.includes("--force");
  for (const d of EDITOR_DEPS) checkout(join(editorDir, d.dir), d.repo, d.commit);

  const stampFile = join(editorDir, ".build-stamp");
  const stamp = EDITOR_DEPS.map((d) => d.commit).join("\n");
  if (!force && existsSync(stampFile) && readFileSync(stampFile, "utf8") === stamp) {
    return console.log("editor build up to date (--force rebuilds)");
  }

  // the Node version cables builds with, through mise (installs it on first use)
  const node = readFileSync(join(editorDir, ".nvmrc"), "utf8").trim();
  const env = { ...process.env, ELECTRON_SKIP_BINARY_DOWNLOAD: "1", npm_config_loglevel: "warn", npm_config_fund: "false", npm_config_audit: "false" };
  const npm = (cwd: string, ...args: string[]) => run("mise", ["exec", `node@${node}`, "--", "npm", ...args], { cwd: join(editorDir, cwd), env });

  // the order of cables_dev's build_standalone.sh: shared, cables, cables_ui. cables_electron is only read (its
  // file-based backend is the model for laterna-control-editor); its build would install Electron.
  npm(".", "ci");
  npm("shared", "ci");
  npm("shared", "run", "build");
  npm("cables", "ci");
  npm("cables", "run", "build");
  npm("cables_ui", "ci");
  npm("cables_ui", "run", "build");
  writeFileSync(stampFile, stamp);
  console.log("editor built in " + editorDir);
}

if (import.meta.url === `file://${process.argv[1]}`) main();
