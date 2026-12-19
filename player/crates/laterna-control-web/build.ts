// Bundles the Web UI: src/ui/operate/main.ts and src/ui/setup/main.ts, with what they import (htl, idiomorph),
// into one ES module each under src/ui/bundle/, which the binary serves. The bundles are committed, so `cargo
// build` needs no Node. `--check`: writes nothing, fails when a committed bundle differs from a fresh one.
//   node build.ts [--check]        (mise r ui:build; cargo test runs --check)
import * as esbuild from "esbuild";
import { readFileSync } from "node:fs";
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
  write: !check,
  logLevel: check ? "error" : "info",
});

if (check) {
  const stale = result.outputFiles!.filter((f) => {
    let committed = "";
    try {
      committed = readFileSync(f.path, "utf8");
    } catch {}
    return committed !== f.text;
  });
  for (const f of stale) console.error(`${relative(crate, f.path)} is not up to date: mise r ui:build`);
  if (stale.length) process.exit(1);
}
