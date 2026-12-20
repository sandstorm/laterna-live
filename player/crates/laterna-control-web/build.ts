// Bundles the Web UI: src/ui/operate/main.ts and src/ui/setup/main.ts, with what they import (htl, idiomorph),
// into one ES module each under src/ui/bundle/, served by lib.rs. The bundles are committed, so `cargo
// build` needs no Node. `--check`: writes nothing, fails when a committed bundle differs from a fresh one.
//   node build.ts [--check]        (mise r ui:build; cargo test runs --check)
import * as esbuild from "esbuild";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, relative } from "node:path";
import { fileURLToPath } from "node:url";

const crate = dirname(fileURLToPath(import.meta.url));
const check = process.argv.includes("--check");

const result = await esbuild.build({
  absWorkingDir: crate,
  entryPoints: { operate: "src/ui/operate/main.ts", setup: "src/ui/setup/main.ts" },
  outdir: "src/ui/bundle",
  bundle: true,
  format: "esm",
  // the iPad's Safari and current desktop browsers
  target: ["safari16", "chrome110", "firefox110"],
  charset: "utf8",
  legalComments: "inline",
  write: false,
  logLevel: check ? "error" : "info",
});

// esbuild names each bundled module in a comment, by its path as found: from another git worktree that path may
// lead through the main checkout. Shortened to `node_modules/…`, a bundle is the same wherever it is built.
const bundles = result.outputFiles!.map((f) => ({
  path: f.path,
  text: f.text.replace(/^\/\/ [^\n]*?(node_modules\/)/gm, "// $1"),
}));

if (!check) {
  // only what changed: an unchanged bundle keeps its time, and cargo does not build again
  for (const b of bundles) if (!existsSync(b.path) || readFileSync(b.path, "utf8") !== b.text) writeFileSync(b.path, b.text);
} else {
  const stale = bundles.filter((f) => {
    const committed = existsSync(f.path) ? readFileSync(f.path, "utf8") : "";
    return committed !== f.text;
  });
  for (const f of stale) console.error(`${relative(crate, f.path)} is not up to date: mise r ui:build`);
  if (stale.length) process.exit(1);
}
