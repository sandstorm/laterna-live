// Vendors the DeckLink SDK headers: `mise run decklink:sdk`.
//
// Blackmagic only hands out the SDK after a registration form, so it can't be fetched like the other deps. This
// script explains the download when the zip is missing; once it is in .deps/decklink-sdk/ it checks the zip,
// extracts Mac/include and Linux/include into player/crates/laterna-io-decklink/vendor/decklink/{mac,linux} and validates them.
//
// Only the include folders are vendored: the SDK EULA (clause 0.1) exempts /Mac/Include, /Win/Include and
// /Linux/Include from its no-redistribution clauses; those files carry their own permissive notice, which must
// stay in every copy. Samples, docs and the rest of the SDK stay out of the repo.
//
// The vendored headers are committed, so building the player never needs the SDK. Run this only to update.

import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..");
const sdkDir = join(root, ".deps", "decklink-sdk");
const vendor = join(root, "player", "crates", "laterna-io-decklink", "vendor", "decklink");
const DOWNLOAD = "https://www.blackmagicdesign.com/developer/products/capture-and-playback/sdk-and-software";

// sha256 of SDK zips checked by hand (licence notice read, EULA clause 0.1 present). Other versions are
// accepted after the same automatic checks, with a warning to read the EULA once.
const KNOWN: Record<string, string> = {
  "16.6": "b96777b6371f3f9e01a5ebef0bc790f180e35d06fe47e98046c787934016408e",
};

function fail(msg: string): never {
  console.error(`\ndecklink:sdk: ${msg}`);
  process.exit(1);
}

function guide(): never {
  console.log(`
DeckLink SDK not found in .deps/decklink-sdk/.

Blackmagic requires a (free) registration, so it has to be downloaded by hand:

  1. Open ${DOWNLOAD}
  2. Pick "Desktop Video <version> SDK" (Desktop Video is the DeckLink driver; that SDK is the DeckLink SDK).
     Prefer the version of the Desktop Video driver installed on the playout machines: a driver older than the
     SDK may not provide the interfaces the player asks for.
  3. Fill in the form, accept the EULA, download Blackmagic_DeckLink_SDK_<version>.zip.
  4. Move the zip (don't unpack it) to:
       ${sdkDir}/
  5. Run again:  mise run decklink:sdk
`);
  process.exit(1);
}

// ---- 1. find the zip ------------------------------------------------------------------------------------
mkdirSync(sdkDir, { recursive: true });
const zips = readdirSync(sdkDir).filter((f) => /^Blackmagic_DeckLink_SDK_[\d.]+\.zip$/.test(f));
if (zips.length === 0) guide();
const zipVersion = (f: string) => f.match(/_([\d.]+)\.zip$/)![1];
zips.sort((a, b) => cmpVersion(zipVersion(a), zipVersion(b)));
const zipName = zips[zips.length - 1];
const version = zipVersion(zipName);
const zipPath = join(sdkDir, zipName);
if (zips.length > 1) console.log(`several SDK zips, using the newest: ${zipName}`);

// ---- 2. check the zip ---------------------------------------------------------------------------------
const sha = createHash("sha256").update(readFileSync(zipPath)).digest("hex");
if (KNOWN[version] && KNOWN[version] !== sha) {
  fail(`${zipName}: sha256 ${sha} does not match the known ${version} zip (${KNOWN[version]}). Download it again.`);
}
if (!KNOWN[version]) {
  console.warn(`warning: SDK ${version} has not been checked by hand yet. Read "End User License Agreement.pdf" in the zip`);
  console.warn(`         once: clause 0.1 must still exempt the include folders. Then add its sha256 to KNOWN in this script:`);
  console.warn(`         "${version}": "${sha}"`);
}
const list = spawnSync("unzip", ["-Z1", zipPath], { encoding: "utf8", maxBuffer: 64 << 20 });
if (list.status !== 0) fail(`${zipName}: not a readable zip (${list.stderr.trim()})`);
const top = `Blackmagic DeckLink SDK ${version}/`;
const entries = list.stdout.split("\n").filter(Boolean);
for (const want of ["Mac/include/DeckLinkAPI.h", "Mac/include/DeckLinkAPIDispatch.cpp", "Linux/include/DeckLinkAPI.h", "Linux/include/DeckLinkAPIDispatch.cpp"]) {
  if (!entries.includes(top + want)) fail(`${zipName}: ${top + want} missing; is this the DeckLink (Desktop Video) SDK?`);
}

// ---- 3. extract the include folders -------------------------------------------------------------------
const tmp = join(sdkDir, "extract");
rmSync(tmp, { recursive: true, force: true });
mkdirSync(tmp);
const ex = spawnSync("unzip", ["-q", zipPath, `${top}Mac/include/*`, `${top}Linux/include/*`, "-d", tmp], { stdio: "inherit" });
if (ex.status !== 0) fail("unzip failed");

// ---- 4. validate ------------------------------------------------------------------------------------------
const NOTICE = "Permission is hereby granted, free of charge, to any person or organization";
const platforms: [string, string][] = [["mac", "Mac"], ["linux", "Linux"]];
let fileCount = 0;
for (const [, sdkName] of platforms) {
  const dir = join(tmp, top, sdkName, "include");
  for (const f of readdirSync(dir)) {
    const p = join(dir, f);
    if (!statSync(p).isFile()) fail(`unexpected folder ${sdkName}/include/${f}`);
    const head = readFileSync(p, "utf8").slice(0, 4000);
    if (!head.includes(NOTICE)) fail(`${sdkName}/include/${f} has no Blackmagic licence notice; not vendoring it`);
    fileCount++;
  }
  const v = readFileSync(join(dir, "DeckLinkAPIVersion.h"), "utf8").match(/BLACKMAGIC_DECKLINK_API_VERSION_STRING\s+"([^"]+)"/);
  if (!v) fail(`${sdkName}/include/DeckLinkAPIVersion.h: no version string`);
  if (v[1] !== version) fail(`${sdkName}/include/DeckLinkAPIVersion.h says ${v[1]}, the zip name says ${version}`);
}

// ---- 5. replace player/crates/laterna-io-decklink/vendor/decklink -----------------------------------------------------------------
rmSync(vendor, { recursive: true, force: true });
for (const [ours, sdkName] of platforms) {
  mkdirSync(join(vendor, ours), { recursive: true });
  const r = spawnSync("cp", ["-p", ...readdirSync(join(tmp, top, sdkName, "include")).map((f) => join(tmp, top, sdkName, "include", f)), join(vendor, ours)]);
  if (r.status !== 0) fail("copy failed");
}
rmSync(tmp, { recursive: true, force: true });
writeFileSync(
  join(vendor, "README.md"),
  `# DeckLink SDK headers (vendored)

The \`Mac/include\` and \`Linux/include\` folders of the Blackmagic DeckLink SDK ${version}
(\`${zipName}\`, sha256 \`${sha}\`), copied unchanged by \`mise run decklink:sdk\` (tools/decklink-sdk.ts).

Licence: each file carries Blackmagic's notice, which allows use, distribution and sub-licensing as long as the
notice stays in every copy. Clause 0.1 of the SDK EULA exempts these include folders from the EULA's
redistribution limits; the rest of the SDK (samples, docs) is not vendored. "DeckLink" is a Blackmagic Design
trademark.

At run time the player loads the driver (Desktop Video) through DeckLinkAPIDispatch.cpp; without it, DeckLink
outputs report that no driver is installed. Install Desktop Video ${version} or newer on playout machines.

To update: download a newer SDK zip into .deps/decklink-sdk/ and run \`mise run decklink:sdk\`.
`,
);
console.log(`decklink:sdk: vendored ${fileCount} files of SDK ${version} into player/crates/laterna-io-decklink/vendor/decklink/{mac,linux}`);

// ---- 6. driver check (informative) ------------------------------------------------------------------------
const plist = "/Library/Frameworks/DeckLinkAPI.framework/Resources/Info.plist";
if (process.platform === "darwin") {
  const r = existsSync(plist) ? spawnSync("plutil", ["-extract", "CFBundleShortVersionString", "raw", plist], { encoding: "utf8" }) : null;
  const driver = r?.status === 0 ? r.stdout.trim() : null;
  if (!driver) console.log("Desktop Video driver: not installed on this Mac");
  else {
    const older = cmpVersion(driver, version) < 0;
    console.log(`Desktop Video driver: ${driver}${older ? ` (older than SDK ${version}: update it to use the new interfaces)` : ""}`);
  }
}

/** "14.5" vs "16.6": negative when a is older. */
function cmpVersion(a: string, b: string): number {
  const [x, y] = [a.split(".").map(Number), b.split(".").map(Number)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) - (y[i] ?? 0);
  return 0;
}
