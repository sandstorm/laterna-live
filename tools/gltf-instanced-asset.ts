// Writes conformance/cases/assets/gltf-instanced.glb, the EXT_mesh_gpu_instancing glTF of the gltf-v5-instancing case.
//   node tools/gltf-instanced-asset.ts
//
// One box mesh (half size 0.2, material "orange") and one quad mesh (material "teal"):
//   node 0 "Ring"   box, 10 instances on a circle of radius 1.2: TRANSLATION, ROTATION (about y), SCALE
//   node 1 "Column" quad at x 2, 4 instances with TRANSLATION only (stacked in y)
//   node 2 "Single" the box again without instancing, at the centre (the mesh is drawn instanced and plain)
import { writeFileSync } from "node:fs";

const chunks: Buffer[] = [];
let offset = 0;
const views: object[] = [];
const accessors: object[] = [];

function addAccessor(data: number[], type: "SCALAR" | "VEC2" | "VEC3" | "VEC4", componentType: 5126 | 5123, target?: number, minmax = false) {
  const raw = componentType === 5126 ? Buffer.from(new Float32Array(data).buffer) : Buffer.from(new Uint16Array(data).buffer);
  const view: any = { buffer: 0, byteOffset: offset, byteLength: raw.length };
  if (target) view.target = target;
  views.push(view);
  const pad = (4 - (raw.length % 4)) % 4;
  chunks.push(pad ? Buffer.concat([raw, Buffer.alloc(pad)]) : raw);
  offset += raw.length + pad;
  const comps = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[type];
  const acc: any = { bufferView: views.length - 1, componentType, count: data.length / comps, type };
  if (minmax) {
    acc.min = [0, 1, 2].map((k) => Math.min(...data.filter((_, i) => i % 3 === k)));
    acc.max = [0, 1, 2].map((k) => Math.max(...data.filter((_, i) => i % 3 === k)));
  }
  accessors.push(acc);
  return accessors.length - 1;
}

function box(h: number) {
  const pos: number[] = [], nrm: number[] = [], idx: number[] = [];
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
    }
    idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
  }
  return {
    attributes: { POSITION: addAccessor(pos, "VEC3", 5126, 34962, true), NORMAL: addAccessor(nrm, "VEC3", 5126, 34962) },
    indices: addAccessor(idx, "SCALAR", 5123, 34963),
  };
}

const boxPrim = box(0.2);
const quadPrim = {
  attributes: {
    POSITION: addAccessor([-0.3, -0.15, 0, 0.3, -0.15, 0, 0.3, 0.15, 0, -0.3, 0.15, 0], "VEC3", 5126, 34962, true),
    NORMAL: addAccessor([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1], "VEC3", 5126, 34962),
  },
  indices: addAccessor([0, 1, 2, 0, 2, 3], "SCALAR", 5123, 34963),
};

const N = 10, tr: number[] = [], rot: number[] = [], sc: number[] = [];
for (let i = 0; i < N; i++) {
  const a = (i / N) * Math.PI * 2;
  tr.push(Math.cos(a) * 1.2, Math.sin(a) * 1.2, 0);
  // unnormalized on purpose (the loader normalizes): about y by a
  rot.push(0, Math.sin(a / 2) * 2, 0, Math.cos(a / 2) * 2);
  const s = 0.6 + (i / N) * 0.8;
  sc.push(s, s, s);
}
const ringT = addAccessor(tr, "VEC3", 5126);
const ringR = addAccessor(rot, "VEC4", 5126);
const ringS = addAccessor(sc, "VEC3", 5126);
const colT = addAccessor([0, -0.75, 0, 0, -0.25, 0, 0, 0.25, 0, 0, 0.75, 0], "VEC3", 5126);

const json = {
  asset: { version: "2.0", generator: "cables-native gltf-instanced-asset.ts" },
  extensionsUsed: ["EXT_mesh_gpu_instancing"],
  scene: 0,
  scenes: [{ nodes: [0, 1, 2] }],
  nodes: [
    { name: "Ring", mesh: 0, extensions: { EXT_mesh_gpu_instancing: { attributes: { TRANSLATION: ringT, ROTATION: ringR, SCALE: ringS } } } },
    { name: "Column", mesh: 1, translation: [2, 0, 0], extensions: { EXT_mesh_gpu_instancing: { attributes: { TRANSLATION: colT } } } },
    { name: "Single", mesh: 0, rotation: [0.2, 0.3, 0, 0.932737905] },
  ],
  meshes: [
    { name: "Box", primitives: [{ ...boxPrim, material: 0 }] },
    { name: "Quad", primitives: [{ ...quadPrim, material: 1 }] },
  ],
  materials: [
    { name: "orange", pbrMetallicRoughness: { baseColorFactor: [1, 0.55, 0.15, 1], metallicFactor: 0, roughnessFactor: 0.7 } },
    { name: "teal", pbrMetallicRoughness: { baseColorFactor: [0.1, 0.7, 0.7, 1], metallicFactor: 0 }, doubleSided: true },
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
const out = new URL("../conformance/cases/assets/gltf-instanced.glb", import.meta.url);
writeFileSync(out, Buffer.concat([header, jh, jsonBuf, bh, bin]));
console.log("wrote", out.pathname);
