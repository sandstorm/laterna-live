// Renders a still of every tutorial lesson and of the showcase's brand and looks with the native player into the img/ folder
// beside its guide: tutorial/img/<lesson>.png, shows/showcase/img/<look>.png. Needs laterna-render (mise r laterna:build).
//
//   node tools/tutorial-stills.ts [<name filters, comma separated>]      (mise r tutorial:stills)
//
// Each lesson renders at half its ME's size (the LED lesson at the wall's own 768 x 256) at the frame given below,
// with no audio input (silence: the audio lessons show their resting state). Keys (transparent patches: chapter 5,
// key-... lessons) are laid over a dark backdrop, as they would be over a program.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { crc32, deflateSync, inflateSync } from "node:zlib";
import { LOOKS } from "./tutorial-looks/index.ts";

const root = new URL("..", import.meta.url).pathname;
/** the shows with a guide: their folder and where its pictures go */
const SHOWS = [
  [join(root, "tutorial/show"), join(root, "tutorial/img")],
  [join(root, "shows/showcase"), join(root, "shows/showcase/img")],
];
const only = process.argv[2] ?? "";
const renderer = process.env.LATERNA_RENDER || join(root, "player/target/release/laterna-render");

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
  "14a-logo-dots": [960, 540, 240],
  "14b-logo-light": [960, 540, 40],
  "key-14c-logo-dissolve": [960, 540, 30],
  "key-14d-logo-morph": [960, 540, 60],
  "15a-neos-mosaic": [960, 540, 60],
  "15b-sandstorm-hits": [960, 540, 64],
  "15c-sandstorm-dunes": [960, 540, 60],
  "15d-glow-columns": [960, 540, 60],
  "15e-tile-floor": [960, 540, 60],
  "16a-iris": [960, 540, 60],
  "16a2-iris-ops": [960, 540, 60],
  "16b-warp": [960, 540, 60],
  "16c-contours": [960, 540, 60],
  "16c2-contours-ops": [960, 540, 60],
  "16d-ring-tunnel": [960, 540, 60],
  "16d2-ring-tunnel-ops": [960, 540, 60],
  "16e-halftone-logo": [960, 540, 60],
  "16f-burst": [960, 540, 80],
  "16g-logo-rays": [960, 540, 60],
  "16g2-logo-rays-ops": [960, 540, 60],
  "16h-logo-embers": [960, 540, 120],
  "16i-blobs": [960, 540, 60],
  "16i2-blobs-ops": [960, 540, 60],
  "16j-cells": [960, 540, 60],
  "16j2-cells-ops": [960, 540, 60],
  "16k-glass-cubes": [960, 540, 60],
  "16l-wormhole": [960, 540, 60],
  "16m-logo-streaks": [960, 540, 60],
  // the audio looks (tools/tutorial-looks): their own still frame
  ...Object.fromEntries(LOOKS.map((look) => [look.name, [960, 540, look.still ?? 60]])),
};

/** the backdrop under keys (premultiplied RGBA from the player): a dark slate */
const BACKDROP = [0x1c, 0x1f, 0x2b];

/** RGBA8 rows of a PNG (8-bit RGBA, any filter) */
function decode(png: Buffer): { w: number; h: number; px: Buffer } {
  let off = 8, w = 0, h = 0;
  const idat: Buffer[] = [];
  while (off < png.length) {
    const len = png.readUInt32BE(off);
    const type = png.toString("ascii", off + 4, off + 8);
    const d = png.subarray(off + 8, off + 8 + len);
    if (type === "IHDR") (w = d.readUInt32BE(0)), (h = d.readUInt32BE(4));
    if (type === "IDAT") idat.push(d);
    off += 12 + len;
  }
  const raw = inflateSync(Buffer.concat(idat)), st = w * 4 + 1, px = Buffer.alloc(w * h * 4);
  for (let y = 0; y < h; y++) {
    const ft = raw[y * st];
    for (let x = 0; x < w * 4; x++) {
      const a = raw[y * st + 1 + x], i = y * w * 4 + x;
      const l = x >= 4 ? px[i - 4] : 0, u = y > 0 ? px[i - w * 4] : 0, ul = x >= 4 && y > 0 ? px[i - w * 4 - 4] : 0;
      let v = a;
      if (ft === 1) v = a + l;
      else if (ft === 2) v = a + u;
      else if (ft === 3) v = a + ((l + u) >> 1);
      else if (ft === 4) { const p = l + u - ul, pa = Math.abs(p - l), pb = Math.abs(p - u), pc = Math.abs(p - ul); v = a + (pa <= pb && pa <= pc ? l : pb <= pc ? u : ul); }
      px[i] = v & 255;
    }
  }
  return { w, h, px };
}

/** an opaque PNG of the key over the backdrop */
function overBackdrop(png: Buffer): Buffer {
  const { w, h, px } = decode(png);
  const raw = Buffer.alloc(h * (w * 4 + 1));
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = (y * w + x) * 4, o = y * (w * 4 + 1) + 1 + x * 4, a = px[i + 3] / 255;
    for (let k = 0; k < 3; k++) raw[o + k] = Math.min(255, Math.round(px[i + k] + BACKDROP[k] * (1 - a)));
    raw[o + 3] = 255;
  }
  const chunk = (type: string, data: Buffer) => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(data.length, 0);
    head.write(type, 4, "ascii");
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
    return Buffer.concat([head, data, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0), ihdr.writeUInt32BE(h, 4), (ihdr[8] = 8), (ihdr[9] = 6);
  return Buffer.concat([png.subarray(0, 8), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]);
}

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

const tmp = mkdtempSync(join(tmpdir(), "cn-stills-"));
for (const [show, img] of SHOWS) for (const chapter of readdirSync(show, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name).sort()) {
  mkdirSync(img, { recursive: true });
  for (const lesson of readdirSync(join(show, chapter)).sort()) {
    const patch = join(show, chapter, lesson, "patch.json");
    if (!existsSync(patch) || !STILLS[lesson] || !only.split(",").some((f) => lesson.includes(f))) continue;
    const [w, h, frame] = STILLS[lesson];
    const out = join(tmp, lesson);
    execFileSync(renderer, ["render", "--patch", patch, "--out", out, "--width", String(w), "--height", String(h), "--frames", String(frame), "--seed", "7"], { stdio: ["ignore", "ignore", "inherit"] });
    const png = readFileSync(join(out, `frame_${String(frame).padStart(4, "0")}.png`));
    const key = chapter.startsWith("5-") || lesson.startsWith("key-");
    writeFileSync(join(img, `${lesson}.png`), key ? overBackdrop(png) : recompress(png));
    console.log(`${lesson}: ${w}x${h}, frame ${frame}`);
  }
}
rmSync(tmp, { recursive: true, force: true });
