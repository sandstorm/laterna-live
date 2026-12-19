// Plays a public cables.gl patch from its URL in the native player, and follows its saves.
//   node tools/play-url.ts <url | shortId> [--poll <seconds>] [--no-live] [-- <player play flags>]
//   mise r play:url -- https://cables.gl/p/<id> -- --fullscreen --display 1
//
// The project is fetched like the challenge patches (lib/challenges.ts fetchProject) into
// .corpus/url/<id>/ and played with `play --watch`. Every --poll seconds (default 3) the project's
// `updated` time is checked; after a save in the cables.gl editor the patch is fetched again and the
// player swaps it in. Only saved versions are seen, and only public patches can be fetched.
import { spawn } from "node:child_process";
import { join } from "node:path";
import { fetchProject, projectUpdated } from "../conformance/lib/challenges.ts";
import { paths } from "../conformance/lib/config.ts";

const argv = process.argv.slice(2);
const sep = argv.indexOf("--");
const own = sep < 0 ? argv : argv.slice(0, sep);
const playerArgs = sep < 0 ? [] : argv.slice(sep + 1);
const input = own.find((a, i) => !a.startsWith("--") && own[i - 1] !== "--poll");
if (!input) {
  console.error("usage: node tools/play-url.ts <cables.gl url | shortId> [--poll <seconds>] [--no-live] [-- <play flags>]");
  process.exit(2);
}
const pollIdx = own.indexOf("--poll");
const poll = pollIdx >= 0 ? Number(own[pollIdx + 1]) : 3;
const live = !own.includes("--no-live");

/** cables.gl/p/<id>, /edit/<id>, /view/<id>, /viewer/<id>, sandbox.cables.gl/viewer/<id>, or the id itself */
function shortIdOf(s: string): string {
  const m = s.match(/\/(?:p|edit|view|viewer|sandboxviewer)\/([A-Za-z0-9_-]+)/);
  if (m) return m[1];
  if (/^[A-Za-z0-9_-]+$/.test(s)) return s;
  throw new Error(`not a cables.gl patch URL: ${s}`);
}

const id = shortIdOf(input);
const dir = join(paths.corpusDir, "url", id);
console.log(`fetching ${id} ...`);
const first = await fetchProject(id, dir);
console.log(`fetched ${first.summary}`);
if (first.patchOps.length) console.log(`note: ops the player may not have: ${first.patchOps.join(" ")}`);
let updated = first.updated;

const player = spawn(paths.laterna, ["play", "--patch", join(dir, "patch.json"), "--assets", join(dir, "assets"), ...(live ? ["--watch"] : []), ...playerArgs], { stdio: "inherit" });
player.on("exit", (code) => process.exit(code ?? 0));
process.on("SIGINT", () => player.kill("SIGINT"));

if (live) {
  console.log(`following saves every ${poll}s (--no-live turns this off)`);
  let busy = false;
  setInterval(async () => {
    if (busy) return;
    busy = true;
    try {
      const now = await projectUpdated(id);
      if (now !== updated) {
        const r = await fetchProject(id, dir, () => {});
        updated = r.updated;
        console.log(`saved on cables.gl (${now}): reloading, ${r.summary}`);
      }
    } catch (e) {
      console.log(`poll failed: ${(e as Error).message}`);
    } finally {
      busy = false;
    }
  }, poll * 1000);
}
