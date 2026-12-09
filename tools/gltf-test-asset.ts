// Writes conformance/cases/assets/gltf-test.glb, the self-made glTF scene of the gltf-* op cases.
//   node tools/gltf-test-asset.ts
//
// Scene (node order matters for the ops):
//   0 "Root"     no mesh, translation (0, 0.2, 0), children 1, 2
//   1 "Box"      mesh "Box" (24 vertices with normals + uvs, uint16 indices), rotated 30° about Y, scale (1.6, 0.6, 1)
//   2 "Pyramid"  mesh "Pyramid" (5 vertices, no normals: GltfScene calculates flat ones), translation (1.6, -0.3, 0), child 3
//   3 "Tip"      mesh "Box" again, translation (0, 1.1, 0), scale 0.3, rotated 45° about Z
//   4 "Cam"      perspective camera at (1, 1.5, 6), tilted down 12° (root node)
//   5 "Lonely"   mesh "Strip" (two unindexed triangles with normals), translation (-1.8, -0.6, 0.5) (root node)
import { writeFileSync } from "node:fs";

const chunks: Buffer[] = [];
let offset = 0;
const views: object[] = [];
const accessors: object[] = [];

function pad4(b: Buffer) {
  const n = (4 - (b.length % 4)) % 4;
  return n ? Buffer.concat([b, Buffer.alloc(n)]) : b;
}

function addAccessor(data: number[], type: "SCALAR" | "VEC2" | "VEC3", componentType: 5126 | 5123, target: number, minmax = false) {
  const buf = componentType === 5126 ? Buffer.from(new Float32Array(data).buffer) : Buffer.from(new Uint16Array(data).buffer);
  const b = pad4(buf);
  views.push({ buffer: 0, byteOffset: offset, byteLength: buf.length, target });
  chunks.push(b);
  offset += b.length;
  const comps = { SCALAR: 1, VEC2: 2, VEC3: 3 }[type];
  const acc: any = { bufferView: views.length - 1, componentType, count: data.length / comps, type };
  if (minmax) {
    acc.min = [0, 1, 2].map((k) => Math.min(...data.filter((_, i) => i % 3 === k)));
    acc.max = [0, 1, 2].map((k) => Math.max(...data.filter((_, i) => i % 3 === k)));
  }
  accessors.push(acc);
  return accessors.length - 1;
}

// box: 6 faces x 4 vertices
const pos: number[] = [], nrm: number[] = [], uv: number[] = [], idx: number[] = [];
const faces: [number[], number[], number[]][] = [
  // normal, u axis, v axis
  [[0, 0, 1], [1, 0, 0], [0, 1, 0]], [[0, 0, -1], [-1, 0, 0], [0, 1, 0]],
  [[1, 0, 0], [0, 0, -1], [0, 1, 0]], [[-1, 0, 0], [0, 0, 1], [0, 1, 0]],
  [[0, 1, 0], [1, 0, 0], [0, 0, -1]], [[0, -1, 0], [1, 0, 0], [0, 0, 1]],
];
for (const [n, u, v] of faces) {
  const base = pos.length / 3;
  for (const [su, sv] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) {
    for (let k = 0; k < 3; k++) pos.push(0.5 * (n[k] + su * u[k] + sv * v[k]));
    nrm.push(...n);
    uv.push((su + 1) / 2, (1 - sv) / 2);
  }
  idx.push(base, base + 1, base + 2, base, base + 2, base + 3);
}
const boxPos = addAccessor(pos, "VEC3", 5126, 34962, true);
const boxNrm = addAccessor(nrm, "VEC3", 5126, 34962);
const boxUv = addAccessor(uv, "VEC2", 5126, 34962);
const boxIdx = addAccessor(idx, "SCALAR", 5123, 34963);

// pyramid: square base + apex, no normals
const pyrPos = addAccessor([-0.5, 0, -0.5, 0.5, 0, -0.5, 0.5, 0, 0.5, -0.5, 0, 0.5, 0, 1, 0], "VEC3", 5126, 34962, true);
const pyrIdx = addAccessor([0, 1, 2, 0, 2, 3, 3, 2, 4, 2, 1, 4, 1, 0, 4, 0, 3, 4], "SCALAR", 5123, 34963);

// strip: two unindexed triangles with normals tilted towards +x / -x
const stripPos = addAccessor([0, 0, 0, 0.8, 0, 0, 0, 0.8, 0, 0.8, 0, 0, 0.8, 0.8, 0, 0, 0.8, 0], "VEC3", 5126, 34962, true);
const s = Math.SQRT1_2;
const stripNrm = addAccessor([s, 0, s, s, 0, s, s, 0, s, -s, 0, s, -s, 0, s, -s, 0, s], "VEC3", 5126, 34962);

const quat = (axis: number[], deg: number) => {
  const h = (deg * Math.PI) / 360;
  return [axis[0] * Math.sin(h), axis[1] * Math.sin(h), axis[2] * Math.sin(h), Math.cos(h)];
};

const json = {
  asset: { version: "2.0", generator: "cables-native gltf-test-asset.ts" },
  scene: 0,
  scenes: [{ nodes: [0, 4, 5] }],
  nodes: [
    { name: "Root", translation: [0, 0.2, 0], children: [1, 2] },
    { name: "Box", mesh: 0, rotation: quat([0, 1, 0], 30), scale: [1.6, 0.6, 1] },
    { name: "Pyramid", mesh: 1, translation: [1.6, -0.3, 0], children: [3] },
    { name: "Tip", mesh: 0, translation: [0, 1.1, 0], rotation: quat([0, 0, 1], 45), scale: [0.3, 0.3, 0.3] },
    { name: "Cam", camera: 0, translation: [1, 1.5, 6], rotation: quat([1, 0, 0], -12) },
    { name: "Lonely", mesh: 2, translation: [-1.8, -0.6, 0.5] },
  ],
  cameras: [{ type: "perspective", perspective: { yfov: 0.8, znear: 0.1, zfar: 100, aspectRatio: 16 / 9 } }],
  meshes: [
    { name: "Box", primitives: [{ attributes: { POSITION: boxPos, NORMAL: boxNrm, TEXCOORD_0: boxUv }, indices: boxIdx, material: 0 }] },
    { name: "Pyramid", primitives: [{ attributes: { POSITION: pyrPos }, indices: pyrIdx, material: 1 }] },
    { name: "Strip", primitives: [{ attributes: { POSITION: stripPos, NORMAL: stripNrm } }] },
  ],
  materials: [
    { name: "orange", pbrMetallicRoughness: { baseColorFactor: [1, 0.5, 0.1, 1], metallicFactor: 0, roughnessFactor: 0.8 } },
    { name: "blue", pbrMetallicRoughness: { baseColorFactor: [0.2, 0.4, 1, 1] } },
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
const out = new URL("../conformance/cases/assets/gltf-test.glb", import.meta.url);
writeFileSync(out, Buffer.concat([header, jh, jsonBuf, bh, bin]));
console.log("wrote", out.pathname);
