// Writes conformance/cases/assets/gltf-morph.glb, the morph target glTF of the gltf-morph-targets case.
//   node tools/gltf-morph-asset.ts
//
// One mesh "Sheet": a 1.6 x 1.2 plane of 8 x 6 quads (63 vertices, indexed), material "orange", with
// two morph targets: 0 "Bulge" (z offset 0.5 * (1 - r^2) at the centre, with normal offsets), 1 "Shear"
// (x offset 0.4 * y, no normals). Nodes: "Morph" (x -0.9) plays animation "Weights" (LINEAR, 0..3 s:
// [0,0] [1,0] [0,1] [1,1] [0,0]); "Static" (x 0.9) uses the same mesh without weights.
import { writeFileSync } from "node:fs";

const chunks: Buffer[] = [];
let offset = 0;
const views: object[] = [];
const accessors: object[] = [];

function addAccessor(data: number[], type: "SCALAR" | "VEC3", componentType: 5126 | 5123, target?: number, minmax = false) {
  const raw = componentType === 5126 ? Buffer.from(new Float32Array(data).buffer) : Buffer.from(new Uint16Array(data).buffer);
  const view: any = { buffer: 0, byteOffset: offset, byteLength: raw.length };
  if (target) view.target = target;
  views.push(view);
  const pad = (4 - (raw.length % 4)) % 4;
  chunks.push(pad ? Buffer.concat([raw, Buffer.alloc(pad)]) : raw);
  offset += raw.length + pad;
  const comps = type === "VEC3" ? 3 : 1;
  const acc: any = { bufferView: views.length - 1, componentType, count: data.length / comps, type };
  if (minmax) {
    acc.min = Array.from({ length: comps }, (_, k) => Math.min(...data.filter((_, i) => i % comps === k)));
    acc.max = Array.from({ length: comps }, (_, k) => Math.max(...data.filter((_, i) => i % comps === k)));
  }
  accessors.push(acc);
  return accessors.length - 1;
}

const NX = 8, NY = 6, W = 1.6, H = 1.2;
const pos: number[] = [], nrm: number[] = [], bulge: number[] = [], bulgeN: number[] = [], shear: number[] = [], idx: number[] = [];
for (let j = 0; j <= NY; j++) {
  for (let i = 0; i <= NX; i++) {
    const x = (i / NX - 0.5) * W, y = (j / NY - 0.5) * H;
    pos.push(x, y, 0);
    nrm.push(0, 0, 1);
    const r2 = Math.min(1, (x / (W / 2)) ** 2 + (y / (H / 2)) ** 2);
    bulge.push(0, 0, 0.5 * (1 - r2));
    // normal offset: tilt outwards with the slope
    bulgeN.push(x * 0.8, y * 0.8, -0.2);
    shear.push(0.4 * y, 0, 0);
  }
}
for (let j = 0; j < NY; j++) {
  for (let i = 0; i < NX; i++) {
    const a = j * (NX + 1) + i, b = a + 1, c = a + NX + 2, d = a + NX + 1;
    idx.push(a, b, c, a, c, d);
  }
}
const P = addAccessor(pos, "VEC3", 5126, 34962, true);
const N = addAccessor(nrm, "VEC3", 5126, 34962);
const T0 = addAccessor(bulge, "VEC3", 5126, 34962, true);
const T0N = addAccessor(bulgeN, "VEC3", 5126, 34962);
const T1 = addAccessor(shear, "VEC3", 5126, 34962, true);
const I = addAccessor(idx, "SCALAR", 5123, 34963);
const times = [0, 0.75, 1.5, 2.25, 3];
const tIn = addAccessor(times, "SCALAR", 5126, undefined, true);
const tOut = addAccessor([0, 0, 1, 0, 0, 1, 1, 1, 0, 0], "SCALAR", 5126);

const json = {
  asset: { version: "2.0", generator: "cables-native gltf-morph-asset.ts" },
  scene: 0,
  scenes: [{ nodes: [0, 1] }],
  nodes: [
    { name: "Morph", mesh: 0, translation: [-0.9, 0, 0] },
    { name: "Static", mesh: 0, translation: [0.9, 0, 0] },
  ],
  meshes: [{
    name: "Sheet",
    primitives: [{ attributes: { POSITION: P, NORMAL: N }, indices: I, material: 0, targets: [{ POSITION: T0, NORMAL: T0N }, { POSITION: T1 }] }],
    weights: [0, 0],
    extras: { targetNames: ["Bulge", "Shear"] },
  }],
  materials: [{ name: "orange", pbrMetallicRoughness: { baseColorFactor: [1, 0.55, 0.15, 1], metallicFactor: 0, roughnessFactor: 0.6 }, doubleSided: true }],
  animations: [{
    name: "Weights",
    samplers: [{ input: tIn, output: tOut, interpolation: "LINEAR" }],
    channels: [{ sampler: 0, target: { node: 0, path: "weights" } }],
  }],
  accessors,
  bufferViews: views,
  buffers: [{ byteLength: offset }],
};

const bin = Buffer.concat(chunks);
let jsonBuf = Buffer.from(JSON.stringify(json));
jsonBuf = Buffer.concat([jsonBuf, Buffer.alloc((4 - (jsonBuf.length % 4)) % 4, 0x20)]);
const header = Buffer.alloc(12);
header.write("glTF", 0);
header.writeUInt32LE(2, 4);
header.writeUInt32LE(12 + 8 + jsonBuf.length + 8 + bin.length, 8);
const jh = Buffer.alloc(8);
jh.writeUInt32LE(jsonBuf.length, 0);
jh.write("JSON", 4);
const bh = Buffer.alloc(8);
bh.writeUInt32LE(bin.length, 0);
bh.write("BIN\0", 4);
const out = new URL("../conformance/cases/assets/gltf-morph.glb", import.meta.url);
writeFileSync(out, Buffer.concat([header, jh, jsonBuf, bh, bin]));
console.log("wrote", out.pathname);
