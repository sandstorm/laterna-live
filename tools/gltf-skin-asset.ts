// Writes conformance/cases/assets/gltf-skin.glb, the skinned glTF of the gltf-skin case.
//   node tools/gltf-skin-asset.ts
//
// Joints: node 0 "Root" (origin) with child node 1 "Bend" (y 1). Node 2 "Skinned": mesh "Tube", a square
// tube 0.3 wide from y 0 to y 2 (4 sides x 10 segments, per-side normals), skin 0. JOINTS_0 is
// UNSIGNED_BYTE [0, 1, 0, 0], WEIGHTS_0 float [1 - w, w, 0, 0] with w ramping from 0 at y 0.7 to 1 at y 1.3.
// inverseBindMatrices: identity, translate(0, -1, 0). Animation "Swing" (LINEAR, 0..3 s): Bend rotates
// about z 0 -> 70 -> -50 -> 0 degrees (t 0, 1, 2, 3), Root about y 0 -> 40 -> 0 degrees (t 0, 1.5, 3).
import { writeFileSync } from "node:fs";

const chunks: Buffer[] = [];
let offset = 0;
const views: object[] = [];
const accessors: object[] = [];

type T = "SCALAR" | "VEC3" | "VEC4" | "MAT4";
const COMPS: Record<T, number> = { SCALAR: 1, VEC3: 3, VEC4: 4, MAT4: 16 };
function addAccessor(data: number[], type: T, componentType: 5126 | 5123 | 5121, target?: number, minmax = false) {
  const raw = componentType === 5126 ? Buffer.from(new Float32Array(data).buffer)
    : componentType === 5123 ? Buffer.from(new Uint16Array(data).buffer) : Buffer.from(new Uint8Array(data).buffer);
  const view: any = { buffer: 0, byteOffset: offset, byteLength: raw.length };
  if (target) view.target = target;
  views.push(view);
  const pad = (4 - (raw.length % 4)) % 4;
  chunks.push(pad ? Buffer.concat([raw, Buffer.alloc(pad)]) : raw);
  offset += raw.length + pad;
  const comps = COMPS[type];
  const acc: any = { bufferView: views.length - 1, componentType, count: data.length / comps, type };
  if (minmax) {
    acc.min = Array.from({ length: comps }, (_, k) => Math.min(...data.filter((_, i) => i % comps === k)));
    acc.max = Array.from({ length: comps }, (_, k) => Math.max(...data.filter((_, i) => i % comps === k)));
  }
  accessors.push(acc);
  return accessors.length - 1;
}

const SEG = 10, HW = 0.15, LEN = 2;
const pos: number[] = [], nrm: number[] = [], joints: number[] = [], wts: number[] = [], idx: number[] = [];
// sides: normal, tangent (along which the side spans -HW..HW)
const sides: [number[], number[]][] = [[[0, 0, 1], [1, 0, 0]], [[1, 0, 0], [0, 0, -1]], [[0, 0, -1], [-1, 0, 0]], [[-1, 0, 0], [0, 0, 1]]];
for (const [n, t] of sides) {
  const base = pos.length / 3;
  for (let j = 0; j <= SEG; j++) {
    const y = (j / SEG) * LEN;
    const w = Math.min(1, Math.max(0, (y - 0.7) / 0.6));
    for (const s of [-1, 1]) {
      pos.push(n[0] * HW + t[0] * HW * s, y, n[2] * HW + t[2] * HW * s);
      nrm.push(...n);
      joints.push(0, 1, 0, 0);
      wts.push(1 - w, w, 0, 0);
    }
  }
  for (let j = 0; j < SEG; j++) {
    const a = base + j * 2;
    idx.push(a, a + 1, a + 3, a, a + 3, a + 2);
  }
}
const P = addAccessor(pos, "VEC3", 5126, 34962, true);
const N = addAccessor(nrm, "VEC3", 5126, 34962);
const J = addAccessor(joints, "VEC4", 5121, 34962);
const W = addAccessor(wts, "VEC4", 5126, 34962);
const I = addAccessor(idx, "SCALAR", 5123, 34963);
const IBM = addAccessor([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -1, 0, 1], "MAT4", 5126);
const qz = (deg: number) => [0, 0, Math.sin((deg * Math.PI) / 360), Math.cos((deg * Math.PI) / 360)];
const qy = (deg: number) => [0, Math.sin((deg * Math.PI) / 360), 0, Math.cos((deg * Math.PI) / 360)];
const bendIn = addAccessor([0, 1, 2, 3], "SCALAR", 5126, undefined, true);
const bendOut = addAccessor([0, 70, -50, 0].flatMap(qz), "VEC4", 5126);
const rootIn = addAccessor([0, 1.5, 3], "SCALAR", 5126, undefined, true);
const rootOut = addAccessor([0, 40, 0].flatMap(qy), "VEC4", 5126);

const json = {
  asset: { version: "2.0", generator: "cables-native gltf-skin-asset.ts" },
  scene: 0,
  scenes: [{ nodes: [0, 2] }],
  nodes: [
    { name: "Root", children: [1] },
    { name: "Bend", translation: [0, 1, 0] },
    { name: "Skinned", mesh: 0, skin: 0 },
  ],
  meshes: [{ name: "Tube", primitives: [{ attributes: { POSITION: P, NORMAL: N, JOINTS_0: J, WEIGHTS_0: W }, indices: I, material: 0 }] }],
  skins: [{ name: "Rig", joints: [0, 1], inverseBindMatrices: IBM, skeleton: 0 }],
  materials: [{ name: "teal", pbrMetallicRoughness: { baseColorFactor: [0.2, 0.75, 0.7, 1], metallicFactor: 0, roughnessFactor: 0.5 } }],
  animations: [{
    name: "Swing",
    samplers: [{ input: bendIn, output: bendOut, interpolation: "LINEAR" }, { input: rootIn, output: rootOut, interpolation: "LINEAR" }],
    channels: [{ sampler: 0, target: { node: 1, path: "rotation" } }, { sampler: 1, target: { node: 0, path: "rotation" } }],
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
const out = new URL("../conformance/cases/assets/gltf-skin.glb", import.meta.url);
writeFileSync(out, Buffer.concat([header, jh, jsonBuf, bh, bin]));
console.log("wrote", out.pathname);
