// Checks the native mixer's cross-dissolve against single-patch renders:
// before the fade the output must equal patch A, after it patch B, and in between the
// per-pixel mix A·(1−t) + B·t. Uses two time-independent op cases so the frames line up.
//   node conformance/mixer.ts [--video]   (--video also writes out/mixer/demo.mp4 via ffmpeg)
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { paths } from "./lib/config.ts";
import { decodePng } from "./lib/png.ts";
import { frameName } from "./lib/reference.ts";

const player = paths.player;
const dir = join(paths.out, "mixer");
const patchA = join(paths.out, "reference", "ops", "rectangle-basicmaterial", "patch.json");
const patchB = join(paths.out, "reference", "ops", "circle", "patch.json");
if (!existsSync(patchA) || !existsSync(patchB)) throw new Error("run the op references first (mise r conformance:reference --suite ops)");
rmSync(dir, { recursive: true, force: true });
mkdirSync(dir, { recursive: true });

const run = (args: string[]) => {
  const r = spawnSync(player, args, { encoding: "utf8" });
  if (r.status !== 0) throw new Error(`${player} ${args.join(" ")}\n${r.stderr}`);
};
// fade starts at 0.5 s and lasts 1 s: frame 30 is t=0, 60 is t=0.5, 90 is t=1
run(["mix", "--patch", patchA, "--patch", patchB, "--fade", "0.5:1", "--curve", "linear", "--out", join(dir, "mix"), "--frames", "1,30,45,60,75,90,120"]);
run(["render", "--patch", patchA, "--out", join(dir, "a"), "--frames", "1"]);
run(["render", "--patch", patchB, "--out", join(dir, "b"), "--frames", "1"]);

const A = decodePng(readFileSync(join(dir, "a", frameName(1))));
const B = decodePng(readFileSync(join(dir, "b", frameName(1))));
let failed = 0;
for (const [k, t] of [[1, 0], [30, 0], [45, 0.25], [60, 0.5], [75, 0.75], [90, 1], [120, 1]]) {
  const M = decodePng(readFileSync(join(dir, "mix", frameName(k))));
  let worst = 0;
  for (let i = 0; i < M.data.length; i++) {
    if (i % 4 === 3) continue;
    worst = Math.max(worst, Math.abs(M.data[i] - (A.data[i] * (1 - t) + B.data[i] * t)));
  }
  const ok = worst <= 1;
  if (!ok) failed++;
  console.log(`${ok ? "ok  " : "FAIL"} frame ${String(k).padStart(3)}  fade ${t.toFixed(2)}  max channel error ${worst.toFixed(1)}`);
}

if (process.argv.includes("--video")) {
  const demoA = join(paths.out, "reference", "ops", "timer-rotation", "patch.json");
  const demoB = join(paths.out, "reference", "ops", "sequence-two-shapes", "patch.json");
  run(["mix", "--patch", demoA, "--patch", demoB, "--fade", "1:1.5", "--curve", "smooth", "--out", join(dir, "demo"), "--frames", "1-240"]);
  const ff = spawnSync("ffmpeg", ["-y", "-loglevel", "error", "-framerate", "60", "-start_number", "1", "-i", join(dir, "demo", "frame_%04d.png"), "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", join(dir, "demo.mp4")], { encoding: "utf8" });
  console.log(ff.status === 0 ? "video: " + join(dir, "demo.mp4") : "ffmpeg failed: " + ff.stderr);
}
process.exit(failed ? 1 : 0);
