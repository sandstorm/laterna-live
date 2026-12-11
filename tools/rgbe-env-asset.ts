// Writes conformance/cases/assets/env.rgbe.png, the self-made HDR environment of the pbr-* op cases.
//   node tools/rgbe-env-asset.ts
//
// An equirectangular map (256x128, top row = up) in cables' RGBE PNG encoding (PbrEnvironmentLight's
// DecodeRGBE8: rgb * 2^(a * 255 - 128)): a dim blue sky getting lighter towards the horizon, a warm sun
// (radiance 40) high in the +x direction, a red and a green panel on the horizon and a dark brown floor.
import { writeFileSync } from "node:fs";
import { encodePng } from "../conformance/lib/png.ts";

const W = 256, H = 128;
const data = new Uint8Array(W * H * 4);

function radiance(u: number, v: number): [number, number, number] {
  // u: 0..1 around (azimuth), v: 0 top .. 1 bottom
  const lat = (0.5 - v) * Math.PI; // +pi/2 up
  const lon = (u - 0.5) * 2 * Math.PI;
  const dir = [Math.cos(lat) * Math.cos(lon), Math.sin(lat), Math.cos(lat) * Math.sin(lon)];
  const sun = [Math.cos(0.7) * Math.cos(0.3), Math.sin(0.7), Math.cos(0.7) * Math.sin(0.3)];
  const sunDot = dir[0] * sun[0] + dir[1] * sun[1] + dir[2] * sun[2];
  if (sunDot > 0.995) return [40, 34, 26];
  if (lat < -0.02) return [0.25, 0.16, 0.1]; // floor
  // panels on the horizon
  if (lat < 0.35 && Math.abs(lon - 2.2) < 0.35) return [3, 0.3, 0.2];
  if (lat < 0.35 && Math.abs(lon + 2.0) < 0.3) return [0.3, 2.5, 0.4];
  const t = Math.max(0, lat) / (Math.PI / 2);
  const glow = Math.max(0, sunDot) ** 8 * 0.6;
  return [0.15 + 0.15 * (1 - t) + glow, 0.2 + 0.2 * (1 - t) + glow * 0.8, 0.5 - 0.15 * t + glow * 0.5];
}

for (let y = 0; y < H; y++) {
  for (let x = 0; x < W; x++) {
    const [r, g, b] = radiance((x + 0.5) / W, (y + 0.5) / H);
    const m = Math.max(r, g, b);
    const e = Math.ceil(Math.log2(m));
    const s = 255 / 2 ** e;
    const i = (y * W + x) * 4;
    data[i] = Math.min(255, Math.round(r * s));
    data[i + 1] = Math.min(255, Math.round(g * s));
    data[i + 2] = Math.min(255, Math.round(b * s));
    data[i + 3] = e + 128;
  }
}
writeFileSync(new URL("../conformance/cases/assets/env.rgbe.png", import.meta.url), encodePng({ width: W, height: H, data }));
console.log("wrote conformance/cases/assets/env.rgbe.png");
