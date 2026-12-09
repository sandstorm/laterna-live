// Fetches pinned git checkouts.
//   node conformance/fetch.ts deps     cables, cables_dev and gl-matrix into .deps (the reference runtime)
//   node conformance/fetch.ts corpus   the public example repos from corpus/exports.json into .corpus
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { paths } from "./lib/config.ts";
import { corpusEntries, repoDirName } from "./lib/suites.ts";

/** Bump these together with the reference images you expect. */
const DEPS = [
  { dir: "cables", repo: "https://github.com/cables-gl/cables", commit: "42f64f6cefcc20d954ff7456457c9b68c7527967" },
  { dir: "cables_dev", repo: "https://github.com/cables-gl/cables_dev", commit: "761a8d77d209d7618a192dedc5ba3672deb2980e" },
  { dir: "gl-matrix", repo: "https://github.com/toji/gl-matrix", commit: "accefb6ddf1897a0dc443bbc7664c90e67af6455" }, // v3.4.4
];

function git(args: string[]) {
  const r = spawnSync("git", args, { stdio: "inherit", env: { ...process.env, GIT_LFS_SKIP_SMUDGE: "1" } });
  if (r.status !== 0) throw new Error("git " + args.join(" ") + " failed");
}

function checkout(dest: string, repo: string, commit: string) {
  if (existsSync(join(dest, ".git"))) {
    const head = spawnSync("git", ["-C", dest, "rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim();
    if (head === commit) return console.log(`up to date  ${dest}`);
  } else {
    mkdirSync(dest, { recursive: true });
    git(["init", "-q", dest]);
    git(["-C", dest, "remote", "add", "origin", repo]);
  }
  git(["-C", dest, "fetch", "-q", "--depth", "1", "origin", commit]);
  git(["-C", dest, "checkout", "-q", "FETCH_HEAD"]);
  console.log(`fetched     ${dest} @ ${commit.slice(0, 10)}`);
}

const what = process.argv[2];
if (what === "deps") {
  for (const d of DEPS) checkout(join(paths.root, ".deps", d.dir), d.repo, d.commit);
} else if (what === "corpus") {
  const seen = new Set<string>();
  for (const e of corpusEntries()) {
    const name = repoDirName(e.repo);
    if (seen.has(name)) continue;
    seen.add(name);
    checkout(join(paths.corpusDir, name), e.repo, e.commit);
  }
} else {
  console.error("usage: node conformance/fetch.ts deps|corpus");
  process.exit(1);
}
