// Writes conformance/cases/assets/gltf-textured.glb, the textured glTF of the gltf-texture* / gltf-v5* op cases.
//   node tools/gltf-textured-asset.ts
//
// Images (PNG in the BIN chunk, written with conformance/lib/png.ts):
//   0 "checker"  16x16, 4x4 cells orange/teal, a white top-left cell, alpha 255
//   1 "stripes"  8x32, horizontal red/yellow/blue stripes, the lowest stripe at alpha 128
// Materials:
//   0 "checkerMat"  baseColorTexture 0, metallic 0.2, roughness 0.6
//   1 "stripeMat"   baseColorTexture 1, baseColorFactor (1, 0.8, 0.8, 1)
//   2 "plain"       baseColorFactor (0.3, 0.9, 0.4, 1), metallic 0 (no texture)
// Nodes (root nodes): "Box" mesh "Box" (checkerMat); "Plane" mesh "Plane" (stripeMat) at x 1.5;
// "Duo" mesh "Duo" at x -1.5 with two primitives: a small box (plain) and a quad above it (stripeMat).
import { writeFileSync } from "node:fs";
import { encodePng } from "../conformance/lib/png.ts";

const chunks: Buffer[] = [];
let offset = 0;
const views: any[] = [];
const accessors: object[] = [];

function pad4(b: Buffer) {
  const n = (4 - (b.length % 4)) % 4;
  return n ? Buffer.concat([b, Buffer.alloc(n)]) : b;
}

function addView(buf: Buffer, target?: number) {
  const view: any = { buffer: 0, byteOffset: offset, byteLength: buf.length };
  if (target) view.target = target;
  views.push(view);
  const b = pad4(buf);
  chunks.push(b);
  offset += b.length;
  return views.length - 1;
}

function addAccessor(data: number[], type: "SCALAR" | "VEC2" | "VEC3", componentType: 5126 | 5123, target: number, minmax = false) {
  const buf = componentType === 5126 ? Buffer.from(new Float32Array(data).buffer) : Buffer.from(new Uint16Array(data).buffer);
  const view = addView(buf, target);
  const comps = { SCALAR: 1, VEC2: 2, VEC3: 3 }[type];
  const acc: any = { bufferView: view, componentType, count: data.length / comps, type };
  if (minmax) {
    acc.min = [0, 1, 2].map((k) => Math.min(...data.filter((_, i) => i % 3 === k)));
    acc.max = [0, 1, 2].map((k) => Math.max(...data.filter((_, i) => i % 3 === k)));
  }
  accessors.push(acc);
  return accessors.length - 1;
}

/** a box of half size h: positions, normals, uvs, indices */
function box(h: number) {
  const pos: number[] = [], nrm: number[] = [], uv: number[] = [], idx: number[] = [];
  const faces: [number[], number[], number[]][] = [
    [[0, 0, 1], [1, 0, 0], [0, 1, 0]], [[0, 0, -1], [-1, 0, 0], [0, 1, 0]],
    [[1, 0, 0], [0, 0, -1], [0, 1, 0]], [[-1, 0, 0], [0, 0, 1], [0, 1, 0]],
    [[0, 1, 0], [1, 0, 0], [0, 0, -1]], [[0, -1, 0], [1, 0, 0], [0, 0, 1]],
  ];
  for (const [n, u, v] of faces) {
    const base = pos.length / 3;
    for (const [su, sv] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
      for (let k = 0; k < 3; k++) pos.push(h * (n[k] + su * u[k] + sv * v[k]));
      nrm.push(...n);
      uv.push((su + 1) / 2, (1 - sv) / 2);
    }
    idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
  }
  return {
    attributes: { POSITION: addAccessor(pos, "VEC3", 5126, 34962, true), NORMAL: addAccessor(nrm, "VEC3", 5126, 34962), TEXCOORD_0: addAccessor(uv, "VEC2", 5126, 34962) },
    indices: addAccessor(idx, "SCALAR", 5123, 34963),
  };
}

/** a quad in the xy plane, centre (0, y0, 0), facing +z */
function quad(w: number, h: number, y0: number) {
  const pos = [-w, y0 - h, 0, w, y0 - h, 0, w, y0 + h, 0, -w, y0 + h, 0];
  return {
    attributes: {
      POSITION: addAccessor(pos, "VEC3", 5126, 34962, true),
      NORMAL: addAccessor([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1], "VEC3", 5126, 34962),
      TEXCOORD_0: addAccessor([0, 1, 1, 1, 1, 0, 0, 0], "VEC2", 5126, 34962),
    },
    indices: addAccessor([0, 1, 2, 0, 2, 3], "SCALAR", 5123, 34963),
  };
}

function image(w: number, h: number, px: (x: number, y: number) => number[]) {
  const data = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) data.set(px(x, y), (y * w + x) * 4);
  return addView(Buffer.from(encodePng({ width: w, height: h, data })));
}

const boxPrim = box(0.5);
const planePrim = quad(0.5, 0.7, 0);
const duoBox = box(0.3);
const duoQuad = quad(0.35, 0.25, 0.7);
const checker = image(16, 16, (x, y) => {
  if (x < 4 && y < 4) return [255, 255, 255, 255];
  return ((x >> 2) + (y >> 2)) % 2 ? [240, 130, 30, 255] : [20, 150, 160, 255];
});
const stripes = image(8, 32, (_x, y) => {
  const s = Math.floor(y / 8);
  return [[220, 40, 40, 255], [240, 220, 40, 255], [40, 80, 230, 255], [40, 80, 230, 128]][s];
});

const json = {
  asset: { version: "2.0", generator: "cables-native gltf-textured-asset.ts" },
  scene: 0,
  scenes: [{ nodes: [0, 1, 2] }],
  nodes: [
    { name: "Box", mesh: 0, rotation: [0.2, 0.3, 0, 0.932737905] },
    { name: "Plane", mesh: 1, translation: [1.5, 0, 0] },
    { name: "Duo", mesh: 2, translation: [-1.5, 0, 0] },
  ],
  meshes: [
    { name: "Box", primitives: [{ ...boxPrim, material: 0 }] },
    { name: "Plane", primitives: [{ ...planePrim, material: 1 }] },
    { name: "Duo", primitives: [{ ...duoBox, material: 2 }, { ...duoQuad, material: 1 }] },
  ],
  materials: [
    { name: "checkerMat", pbrMetallicRoughness: { baseColorTexture: { index: 0 }, metallicFactor: 0.2, roughnessFactor: 0.6 } },
    { name: "stripeMat", pbrMetallicRoughness: { baseColorTexture: { index: 1 }, baseColorFactor: [1, 0.8, 0.8, 1] } },
    { name: "plain", pbrMetallicRoughness: { baseColorFactor: [0.3, 0.9, 0.4, 1], metallicFactor: 0 } },
  ],
  textures: [{ source: 0, sampler: 0 }, { source: 1, sampler: 0 }],
  samplers: [{ magFilter: 9728, minFilter: 9728 }],
  images: [
    { name: "checker", mimeType: "image/png", bufferView: checker },
    { name: "stripes", mimeType: "image/png", bufferView: stripes },
  ],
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
const out = new URL("../conformance/cases/assets/gltf-textured.glb", import.meta.url);
writeFileSync(out, Buffer.concat([header, jh, jsonBuf, bh, bin]));
console.log("wrote", out.pathname);
