// Writes conformance/cases/assets/gltf-ordered.glb, the glTF of the gltf-v5-node-order case.
//   node tools/gltf-ordered-asset.ts
//
// A root node "Stack" with three children "Red", "Green", "Blue" (in that order): coplanar quads of
// size 1 x 0.8, each shifted 0.35 in x and -0.2 in y from the previous one, so they overlap. At equal
// depth (depth func LEQUAL) the quad drawn last covers the others: the draw order is visible.
import { writeFileSync } from "node:fs";

const chunks: Buffer[] = [];
let offset = 0;
const views: object[] = [];
const accessors: object[] = [];

function addAccessor(data: number[], type: "SCALAR" | "VEC3", componentType: 5126 | 5123, target: number, minmax = false) {
  const raw = componentType === 5126 ? Buffer.from(new Float32Array(data).buffer) : Buffer.from(new Uint16Array(data).buffer);
  views.push({ buffer: 0, byteOffset: offset, byteLength: raw.length, target });
  const pad = (4 - (raw.length % 4)) % 4;
  chunks.push(pad ? Buffer.concat([raw, Buffer.alloc(pad)]) : raw);
  offset += raw.length + pad;
  const acc: any = { bufferView: views.length - 1, componentType, count: data.length / (type === "VEC3" ? 3 : 1), type };
  if (minmax) {
    acc.min = [0, 1, 2].map((k) => Math.min(...data.filter((_, i) => i % 3 === k)));
    acc.max = [0, 1, 2].map((k) => Math.max(...data.filter((_, i) => i % 3 === k)));
  }
  accessors.push(acc);
  return accessors.length - 1;
}

const quad = {
  POSITION: addAccessor([-0.5, -0.4, 0, 0.5, -0.4, 0, 0.5, 0.4, 0, -0.5, 0.4, 0], "VEC3", 5126, 34962, true),
  NORMAL: addAccessor([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1], "VEC3", 5126, 34962),
};
const indices = addAccessor([0, 1, 2, 0, 2, 3], "SCALAR", 5123, 34963);
const colors: [string, number[]][] = [["Red", [0.9, 0.15, 0.1, 1]], ["Green", [0.15, 0.8, 0.2, 1]], ["Blue", [0.15, 0.3, 0.95, 1]]];

const json = {
  asset: { version: "2.0", generator: "cables-native gltf-ordered-asset.ts" },
  scene: 0,
  scenes: [{ nodes: [0] }],
  nodes: [
    { name: "Stack", children: [1, 2, 3] },
    ...colors.map(([name], i) => ({ name, mesh: i, translation: [(i - 1) * 0.35, (1 - i) * 0.2, 0] })),
  ],
  meshes: colors.map(([name], i) => ({ name, primitives: [{ attributes: quad, indices, material: i }] })),
  materials: colors.map(([name, c]) => ({ name, pbrMetallicRoughness: { baseColorFactor: c, metallicFactor: 0 }, doubleSided: true })),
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
const out = new URL("../conformance/cases/assets/gltf-ordered.glb", import.meta.url);
writeFileSync(out, Buffer.concat([header, jh, jsonBuf, bh, bin]));
console.log("wrote", out.pathname);
