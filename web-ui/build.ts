// Bundles the Web UI into dist/ (index.html, app.js, app.css), which laterna-control-web compiles in. dist/ is committed: `cargo
// build` needs no Node. `--check`: writes nothing, fails when a committed file differs from a fresh one.
//   node build.ts [--check]        (mise r ui:build; cargo test runs --check)
import * as esbuild from "esbuild";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const check = process.argv.includes("--check");

const result = await esbuild.build({
  absWorkingDir: root,
  entryPoints: { app: "src/main.ts" },
  outdir: "dist",
  bundle: true,
  format: "esm",
  // the iPad's Safari and current desktop browsers
  target: ["safari16", "chrome110", "firefox110"],
  charset: "utf8",
  legalComments: "inline",
  write: false,
  logLevel: check ? "error" : "info",
});

// (esbuild names each module by its path as found, which from another git worktree may lead elsewhere)
const files = result.outputFiles.map((file) => ({ path: file.path, text: file.text.replace(/^(\/\/|\/\*) [^\n]*?(node_modules\/)/gm, "$1 $2") }));
files.push({ path: join(root, "dist/index.html"), text: readFileSync(join(root, "src/index.html"), "utf8") });

const stale = files.filter(({ path, text }) => !existsSync(path) || readFileSync(path, "utf8") !== text);
if (check) {
  for (const { path } of stale) console.error(`${path} is not up to date: mise r ui:build`);
  process.exit(stale.length ? 1 : 0);
}
// (only what changed: an unchanged file keeps its time, and cargo does not build again)
mkdirSync(join(root, "dist"), { recursive: true });
for (const { path, text } of stale) writeFileSync(path, text);
