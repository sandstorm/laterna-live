// Fetches pinned git checkouts.
//   node conformance/fetch.ts deps     cables, cables_dev, gl-matrix and Chrome for Testing (.deps/chrome/chrome) into .deps;
//                                      on macOS also ANGLE (.deps/angle), the player's EGL/GLES (Linux uses Mesa)
//   node conformance/fetch.ts corpus   the public example repos from corpus/exports.json into .corpus
//   node conformance/fetch.ts challenges [--update]   cables.gl monthly challenge patches (corpus/challenges.json)
//                                      into .corpus/challenges; --update re-pins the list from the tag listing
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, existsSync, readdirSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { paths } from "./lib/config.ts";
import { corpusEntries, repoDirName } from "./lib/suites.ts";
import { fetchChallenges, updateChallengeList } from "./lib/challenges.ts";

/** Bump these together with the reference images you expect. */
const DEPS = [
  { dir: "cables", repo: "https://github.com/cables-gl/cables", commit: "42f64f6cefcc20d954ff7456457c9b68c7527967" },
  { dir: "cables_dev", repo: "https://github.com/cables-gl/cables_dev", commit: "761a8d77d209d7618a192dedc5ba3672deb2980e" },
  { dir: "gl-matrix", repo: "https://github.com/toji/gl-matrix", commit: "accefb6ddf1897a0dc443bbc7664c90e67af6455" }, // v3.4.4
];

/** Chrome for Testing: the pinned reference browser. */
const CHROME_VERSION = "159.0.8154.59";

/** macOS only: prebuilt ANGLE (Metal backend; BSD-3-Clause) from kivy/angle-builder, universal arm64 + x64.
 *  Chromium links ANGLE statically since ~151, so Chrome itself has no usable libEGL/libGLESv2. */
const ANGLE = {
  release: "chromium-7151_rev1",
  url: "https://github.com/kivy/angle-builder/releases/download/chromium-7151_rev1/angle-macos-universal.tar.gz",
  sha256: "b87f1d0144218a0699859340bfc9864949190d5f4b4d19d4265c3ab561fcd078",
};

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

function cftPlatform(): string {
  const arm = process.arch === "arm64";
  if (process.platform === "darwin") return arm ? "mac-arm64" : "mac-x64";
  if (process.platform === "linux") return arm ? "linux-arm64" : "linux64";
  throw new Error(`no Chrome for Testing build for ${process.platform}`);
}

async function fetchChrome() {
  const dest = join(paths.root, ".deps", "chrome");
  const stamp = join(dest, "VERSION");
  if (existsSync(stamp) && readFileSync(stamp, "utf8").trim() === CHROME_VERSION) return console.log(`up to date  ${dest}`);
  const platform = cftPlatform();
  const url = `https://storage.googleapis.com/chrome-for-testing-public/${CHROME_VERSION}/${platform}/chrome-${platform}.zip`;
  rmSync(dest, { recursive: true, force: true });
  mkdirSync(dest, { recursive: true });
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  const zip = join(dest, "chrome.zip");
  writeFileSync(zip, Buffer.from(await res.arrayBuffer()));
  // ditto keeps the app bundle's framework symlinks intact
  const r = process.platform === "darwin"
    ? spawnSync("ditto", ["-x", "-k", zip, dest], { stdio: "inherit" })
    : spawnSync("unzip", ["-q", zip, "-d", dest], { stdio: "inherit" });
  if (r.status !== 0) throw new Error("unzip failed: " + zip);
  rmSync(zip);

  const root = join(dest, `chrome-${platform}`);
  const app = join(root, "Google Chrome for Testing.app", "Contents");
  const exe = process.platform === "darwin" ? join(app, "MacOS", "Google Chrome for Testing") : join(root, "chrome");
  // a wrapper rather than a symlink: Chrome locates its framework from its own path
  writeFileSync(join(dest, "chrome"), `#!/bin/sh\nexec "${exe}" "$@"\n`);
  chmodSync(join(dest, "chrome"), 0o755);

  writeFileSync(stamp, CHROME_VERSION + "\n");
  console.log(`fetched     ${dest} @ ${CHROME_VERSION} (${platform})`);
}

async function fetchAngle() {
  if (process.platform !== "darwin") return;
  const dest = join(paths.root, ".deps", "angle");
  const stamp = join(dest, "VERSION");
  if (existsSync(stamp) && readFileSync(stamp, "utf8").startsWith(ANGLE.sha256)) return console.log(`up to date  ${dest}`);
  const res = await fetch(ANGLE.url);
  if (!res.ok) throw new Error(`${ANGLE.url}: HTTP ${res.status}`);
  const data = Buffer.from(await res.arrayBuffer());
  const sha = createHash("sha256").update(data).digest("hex");
  if (sha !== ANGLE.sha256) throw new Error(`${ANGLE.url}: sha256 ${sha}, expected ${ANGLE.sha256}`);
  rmSync(dest, { recursive: true, force: true });
  const tmp = join(dest, "unpack");
  mkdirSync(tmp, { recursive: true });
  writeFileSync(join(dest, "angle.tar.gz"), data);
  if (spawnSync("tar", ["-xzf", join(dest, "angle.tar.gz"), "-C", tmp], { stdio: "inherit" }).status !== 0) throw new Error("tar failed");
  for (const lib of ["libEGL.dylib", "libGLESv2.dylib"]) {
    const found = (readdirSync(tmp, { recursive: true }) as string[]).find((f) => f.endsWith("/" + lib) || f === lib);
    if (!found) throw new Error(`${lib} not in ${ANGLE.url}`);
    copyFileSync(join(tmp, found), join(dest, lib));
  }
  rmSync(tmp, { recursive: true, force: true });
  rmSync(join(dest, "angle.tar.gz"));
  writeFileSync(stamp, `${ANGLE.sha256}\nANGLE ${ANGLE.release} from ${ANGLE.url} (BSD-3-Clause)\n`);
  console.log(`fetched     ${dest} @ ${ANGLE.release}`);
}

const what = process.argv[2];
if (what === "deps") {
  for (const d of DEPS) checkout(join(paths.root, ".deps", d.dir), d.repo, d.commit);
  await fetchChrome();
  await fetchAngle();
} else if (what === "corpus") {
  const seen = new Set<string>();
  for (const e of corpusEntries()) {
    const name = repoDirName(e.repo);
    if (seen.has(name)) continue;
    seen.add(name);
    checkout(join(paths.corpusDir, name), e.repo, e.commit);
  }
} else if (what === "challenges") {
  if (process.argv.includes("--update")) await updateChallengeList();
  const only = process.argv.indexOf("--only");
  await fetchChallenges(only > 0 ? process.argv[only + 1] : undefined);
} else {
  console.error("usage: node conformance/fetch.ts deps|corpus|challenges [--update] [--only <id>]");
  process.exit(1);
}
