// Offline render of a patch to ProRes 4444 with alpha (.mov), e.g. for Blackmagic HyperDeck
// playout with fill + key. The patch must use a transparent MainLoop (Ops.Gl.MainLoop_v2,
// "Transparent" on) for the alpha channel to carry anything.
//
//   node tools/render-prores.ts --patch p.json --out clip.mov [--seconds 10] [--fps 60]
//        [--width 1920 --height 1080] [--alpha premultiplied|straight] [--key key.mov]
//
// Alpha: the GL framebuffer holds premultiplied colour (cables blends that way, like the
// browser canvas). "straight" divides colour by alpha before encoding. Which one your
// keyer/player expects is a setting on the hardware side, so check it there.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { paths } from "../conformance/lib/config.ts";
import { decodePng, encodePng } from "../conformance/lib/png.ts";

const { values: a } = parseArgs({
  options: {
    patch: { type: "string" }, out: { type: "string" }, seconds: { type: "string", default: "10" }, fps: { type: "string", default: "60" },
    width: { type: "string", default: "1920" }, height: { type: "string", default: "1080" },
    alpha: { type: "string", default: "premultiplied" }, key: { type: "string" },
  },
});
if (!a.patch || !a.out) throw new Error("usage: --patch <patch.json> --out <clip.mov> (see header)");
const frames = Math.round(Number(a.seconds) * Number(a.fps));
const tmp = mkdtempSync(join(tmpdir(), "cables-prores-"));

const r = spawnSync(paths.render, ["render", "--patch", a.patch, "--out", tmp, "--width", a.width!, "--height", a.height!, "--frames", `1-${frames}`], { stdio: "inherit" });
if (r.status !== 0) process.exit(1);

if (a.alpha === "straight") {
  for (let k = 1; k <= frames; k++) {
    const f = join(tmp, `frame_${String(k).padStart(4, "0")}.png`);
    const img = decodePng(readFileSync(f));
    for (let i = 0; i < img.data.length; i += 4) {
      const al = img.data[i + 3];
      if (al > 0 && al < 255) for (let c = 0; c < 3; c++) img.data[i + c] = Math.min(255, Math.round((img.data[i + c] * 255) / al));
    }
    writeFileSync(f, encodePng(img));
  }
}

const input = ["-y", "-loglevel", "error", "-framerate", a.fps!, "-start_number", "1", "-i", join(tmp, "frame_%04d.png")];
// ProRes 4444 (profile 4) keeps a 16-bit alpha plane; yuva444p10le is the encoder's alpha format.
const enc = spawnSync("ffmpeg", [...input, "-c:v", "prores_ks", "-profile:v", "4", "-pix_fmt", "yuva444p10le", "-alpha_bits", "16", "-vendor", "apl0", a.out], { stdio: "inherit" });
if (enc.status !== 0) process.exit(1);
if (a.key) {
  // Separate key clip (alpha as grey) for setups that play fill and key from two decks/outputs.
  const key = spawnSync("ffmpeg", [...input, "-vf", "alphaextract,format=yuv444p10le", "-c:v", "prores_ks", "-profile:v", "4", "-vendor", "apl0", a.key], { stdio: "inherit" });
  if (key.status !== 0) process.exit(1);
}
rmSync(tmp, { recursive: true, force: true });
console.log(`wrote ${a.out}${a.key ? " and " + a.key : ""} (${frames} frames, ${a.width}x${a.height} @ ${a.fps} fps, ${a.alpha} alpha)`);
