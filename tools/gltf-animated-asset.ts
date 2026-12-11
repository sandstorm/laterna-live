// Writes conformance/cases/assets/gltf-animated.glb, the node animation glTF of the gltf-animation case.
//   node tools/gltf-animated-asset.ts
//
// Three boxes (half size 0.3) with materials red / green / blue:
//   node 0 "Spinner" (x -1): animation "Main" rotation, LINEAR, a full turn about y and a tilt, keys 0..2 s
//                            animation "Alt" translation, LINEAR, up and down, keys 0..3 s
//   node 1 "Mover"   (x 0):  animation "Main" translation, STEP, four positions, keys 0..1.5 s
//   node 2 "Pulse"   (x 1):  animation "Main" scale, CUBICSPLINE, keys from 0.5 s (no key at 0: cables puts
//                            the first in-tangent there), 0.5..2 s
import { writeFileSync } from "node:fs";

const chunks: Buffer[] = [];
let offset = 0;
const views: object[] = [];
const accessors: object[] = [];

function addAccessor(data: number[], type: "SCALAR" | "VEC3" | "VEC4", componentType: 5126 | 5123, target?: number, minmax = false) {
  const raw = componentType === 5126 ? Buffer.from(new Float32Array(data).buffer) : Buffer.from(new Uint16Array(data).buffer);
  const view: any = { buffer: 0, byteOffset: offset, byteLength: raw.length };
  if (target) view.target = target;
  views.push(view);
  const pad = (4 - (raw.length % 4)) % 4;
  chunks.push(pad ? Buffer.concat([raw, Buffer.alloc(pad)]) : raw);
  offset += raw.length + pad;
  const comps = { SCALAR: 1, VEC3: 3, VEC4: 4 }[type];
  const acc: any = { bufferView: views.length - 1, componentType, count: data.length / comps, type };
  if (minmax) {
    acc.min = [0, 1, 2].map((k) => Math.min(...data.filter((_, i) => i % comps === k)));
    acc.max = [0, 1, 2].map((k) => Math.max(...data.filter((_, i) => i % comps === k)));
  }
  if (type === "SCALAR" && minmax) { acc.min = [Math.min(...data)]; acc.max = [Math.max(...data)]; }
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

const prim = box(0.3);
const qy = (a: number, tilt: number) => {
  // rotation about y by a, then about x by tilt: q = qy * qx
  const [sy, cy, sx, cx] = [Math.sin(a / 2), Math.cos(a / 2), Math.sin(tilt / 2), Math.cos(tilt / 2)];
  return [cy * sx, sy * cx, -sy * sx, cy * cx];
};

// Main: Spinner rotation
const rotT = [0, 0.5, 1, 1.5, 2];
const rotIn = addAccessor(rotT, "SCALAR", 5126, undefined, true);
const rotOut = addAccessor(rotT.flatMap((t) => qy((t / 2) * Math.PI * 2, 0.4 * Math.sin(t * 3))), "VEC4", 5126);
// Alt: Spinner translation
const altT = [0, 1.5, 3];
const altIn = addAccessor(altT, "SCALAR", 5126, undefined, true);
const altOut = addAccessor([-1, 0, 0, -1, 0.8, 0, -1, 0, 0], "VEC3", 5126);
// Main: Mover translation, STEP
const movT = [0, 0.5, 1, 1.5];
const movIn = addAccessor(movT, "SCALAR", 5126, undefined, true);
const movOut = addAccessor([0, 0, 0, 0, 0.6, 0, 0.4, 0.6, 0, 0.4, 0, 0], "VEC3", 5126);
// Main: Pulse scale, CUBICSPLINE ([inTangent, value, outTangent] per key)
const pulT = [0.5, 1.25, 2];
const pulIn = addAccessor(pulT, "SCALAR", 5126, undefined, true);
const pulOut = addAccessor([
  0.2, 0.2, 0.2, 1, 1, 1, 0, 0, 0,
  0, 0, 0, 1.8, 0.6, 1.8, 0, 0, 0,
  0, 0, 0, 0.7, 1.4, 0.7, 0.3, 0.3, 0.3,
], "VEC3", 5126);

const json = {
  asset: { version: "2.0", generator: "cables-native gltf-animated-asset.ts" },
  scene: 0,
  scenes: [{ nodes: [0, 1, 2] }],
  nodes: [
    { name: "Spinner", mesh: 0, translation: [-1, 0, 0] },
    { name: "Mover", mesh: 1 },
    { name: "Pulse", mesh: 2, translation: [1, 0, 0], scale: [0.5, 0.5, 0.5] },
  ],
  meshes: [0, 1, 2].map((i) => ({ name: ["Red", "Green", "Blue"][i], primitives: [{ ...prim, material: i }] })),
  materials: [[0.9, 0.2, 0.15, 1], [0.2, 0.8, 0.3, 1], [0.2, 0.35, 0.95, 1]].map((c, i) => ({ name: ["red", "green", "blue"][i], pbrMetallicRoughness: { baseColorFactor: c, metallicFactor: 0 } })),
  animations: [
    {
      name: "Main",
      samplers: [
        { input: rotIn, output: rotOut, interpolation: "LINEAR" },
        { input: movIn, output: movOut, interpolation: "STEP" },
        { input: pulIn, output: pulOut, interpolation: "CUBICSPLINE" },
      ],
      channels: [
        { sampler: 0, target: { node: 0, path: "rotation" } },
        { sampler: 1, target: { node: 1, path: "translation" } },
        { sampler: 2, target: { node: 2, path: "scale" } },
      ],
    },
    {
      name: "Alt",
      samplers: [{ input: altIn, output: altOut, interpolation: "LINEAR" }],
      channels: [{ sampler: 0, target: { node: 0, path: "translation" } }],
    },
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
const out = new URL("../conformance/cases/assets/gltf-animated.glb", import.meta.url);
writeFileSync(out, Buffer.concat([header, jh, jsonBuf, bh, bin]));
console.log("wrote", out.pathname);
