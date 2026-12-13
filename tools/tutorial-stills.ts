// Renders a still of every tutorial lesson with the native player into tutorial/img/<lesson>.png (the guide's
// pictures). Needs a built player (mise r player:build).
//
//   node tools/tutorial-stills.ts [<show dir>] [<img dir>] [<lesson name filter>]      (mise r tutorial:stills)
//
// Each lesson renders at half its ME's size (the LED lesson at the wall's own 768 x 256) at the frame given below,
// with no audio input (silence: the audio lessons show their resting state).
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { crc32, deflateSync, inflateSync } from "node:zlib";

const root = new URL("..", import.meta.url).pathname;
const show = process.argv[2] || join(root, "tutorial/show");
const img = process.argv[3] || join(root, "tutorial/img");
const only = process.argv[4] ?? "";
const player = process.env.CN_PLAYER || join(root, "player/target/release/cables-native");

/** lesson -> [width, height, frame (at 60 per second)] */
const STILLS: Record<string, [number, number, number]> = {
  "01-first-shape": [960, 540, 1],
  "02-time": [960, 540, 150],
  "03-texture-layers": [960, 540, 30],
  "04-slow-background": [960, 540, 30],
  "05-fast-hits": [960, 540, 64],
  "06-audio-level": [960, 540, 10],
  "07-bass-and-beat": [960, 540, 60],
  "08-spectrum-shader": [960, 540, 10],
  "09-dark-room": [960, 540, 60],
  "10-led-wall": [768, 256, 60],
  "11-lt-lower-third": [960, 540, 90],
  "12-key-logo-bug": [960, 540, 90],
  "13a-many-cpu": [960, 540, 30],
  "13b-many-instanced": [960, 540, 30],
  "13c-many-shader": [960, 540, 30],
};

/** the player writes PNGs fast, barely compressed: deflate the image data again (lossless, ~20 x smaller) */
function recompress(png: Buffer): Buffer {
  const chunks: Buffer[] = [png.subarray(0, 8)];
  const idat: Buffer[] = [];
  const chunk = (type: string, data: Buffer) => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(data.length, 0);
    head.write(type, 4, "ascii");
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
    chunks.push(head, data, crc);
  };
  for (let off = 8; off < png.length; ) {
    const len = png.readUInt32BE(off);
    const type = png.toString("ascii", off + 4, off + 8);
    const data = png.subarray(off + 8, off + 8 + len);
    if (type === "IDAT") idat.push(data);
    else if (type === "IEND") chunk("IDAT", deflateSync(inflateSync(Buffer.concat(idat)), { level: 9 })), chunk("IEND", data);
    else chunk(type, data);
    off += 12 + len;
  }
  return Buffer.concat(chunks);
}

mkdirSync(img, { recursive: true });
const tmp = mkdtempSync(join(tmpdir(), "cn-stills-"));
for (const chapter of readdirSync(show, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name).sort()) {
  for (const lesson of readdirSync(join(show, chapter)).sort()) {
    const patch = join(show, chapter, lesson, "patch.json");
    if (!existsSync(patch) || !lesson.includes(only)) continue;
    const [w, h, frame] = STILLS[lesson] ?? [960, 540, 30];
    const out = join(tmp, lesson);
    execFileSync(player, ["render", "--patch", patch, "--out", out, "--width", String(w), "--height", String(h), "--frames", String(frame), "--seed", "7"], { stdio: ["ignore", "ignore", "inherit"] });
    writeFileSync(join(img, `${lesson}.png`), recompress(readFileSync(join(out, `frame_${String(frame).padStart(4, "0")}.png`))));
    console.log(`${lesson}: ${w}x${h}, frame ${frame}`);
  }
}
rmSync(tmp, { recursive: true, force: true });
