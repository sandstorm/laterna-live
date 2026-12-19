// Vendors the Syphon core: `mise run syphon:vendor [-- <commit>]`.
//
// Fetches Syphon-Framework at COMMIT (or the commit given as argument) into .deps/syphon and copies the parts the
// player compiles (no OpenGL/Metal renderers; see player/crates/laterna-io-syphon/vendor/syphon/README.md) into player/crates/laterna-io-syphon/vendor/syphon,
// unchanged. To update: run with the new commit, build (`mise run laterna:build`), check Syphon output
// (`laterna <show folder> --syphon t` + `mise r syphon:grab --server t --out f.png`), then put the
// new commit into COMMIT below and commit both.

import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const COMMIT = "f4761677a45b8034a3c2069ec0f3d2553da81fba";
const REPO = "https://github.com/Syphon/Syphon-Framework";

// classes compiled by laterna-io-syphon's build.rs (.h + .m each), plus single files
const CLASSES = [
  "SyphonServerBase", "SyphonServerConnectionManager", "SyphonPrivate", "SyphonClientBase", "SyphonClientConnectionManager",
  "SyphonServerDirectory", "SyphonMessaging", "SyphonMessageQueue", "SyphonCFMessageReceiver", "SyphonCFMessageSender",
  "SyphonMessageReceiver", "SyphonMessageSender",
];
const FILES = ["SyphonDispatch.c", "SyphonDispatch.h", "Syphon_Prefix.pch", "License.txt"];

const root = join(import.meta.dirname, "..");
const src = join(root, ".deps", "syphon");
const dest = join(root, "player", "crates", "laterna-io-syphon", "vendor", "syphon");
const commit = process.argv[2] ?? COMMIT;

function git(args: string[]) {
  const r = spawnSync("git", args, { stdio: "inherit" });
  if (r.status !== 0) throw new Error("git " + args.join(" ") + " failed");
}

if (!existsSync(join(src, ".git"))) {
  mkdirSync(src, { recursive: true });
  git(["init", "-q", src]);
  git(["-C", src, "remote", "add", "origin", REPO]);
}
git(["-C", src, "fetch", "-q", "--depth", "1", "origin", commit]);
git(["-C", src, "checkout", "-q", "FETCH_HEAD"]);

const files = [...CLASSES.flatMap((c) => [c + ".h", c + ".m"]), ...FILES];
const missing = files.filter((f) => !existsSync(join(src, f)));
if (missing.length) {
  console.error(`syphon:vendor: ${commit} lacks ${missing.join(", ")}; update CLASSES/FILES in tools/syphon-vendor.ts`);
  process.exit(1);
}
for (const f of readdirSync(dest, { withFileTypes: true })) if (f.isFile()) rmSync(join(dest, f.name));
mkdirSync(dest, { recursive: true });
for (const f of files) copyFileSync(join(src, f), join(dest, f));
writeFileSync(
  join(dest, "README.md"),
  `# Syphon (vendored subset)

The server/client core of [Syphon-Framework](${REPO}) at commit
\`${commit}\`, copied unchanged by \`mise run syphon:vendor\` (tools/syphon-vendor.ts); BSD-2-Clause, see License.txt.

Only the parts that don't need OpenGL or Metal: discovery (SyphonServerDirectory), the IOSurface
server/client base classes and the messaging between them. The player renders with ANGLE and shares
frames through the server's IOSurface itself (\`native/syphon_shim.m\`, \`src/lib.rs\` of laterna-io-syphon),
so the framework's OpenGL/Metal renderers aren't needed. The crate's \`build.rs\` compiles these files with
the \`cc\` crate on macOS (the laterna binary's feature \`syphon\`, on by default); no Xcode project or Syphon.framework.

To update: see tools/syphon-vendor.ts.
`,
);
console.log(`syphon:vendor: ${files.length} files of ${commit.slice(0, 12)} -> player/crates/laterna-io-syphon/vendor/syphon`);
if (commit !== COMMIT) console.log(`now set COMMIT in tools/syphon-vendor.ts to ${commit} once Syphon output is checked`);
