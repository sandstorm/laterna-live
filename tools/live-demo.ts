// Writes out/live-demo/: a folder for the switcher (`laterna <folder>`) (one subfolder per patch, each with its patch.json
// and the assets it names), made from a few conformance cases (glTF, PBR, textures): a switcher test with
// heavier patches than shows/neoscon (`mise r laterna:show --show out/live-demo`).
//   node tools/live-demo.ts [<out dir>]
import { copyFileSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { cases } from "../conformance/cases/index.ts";

const PICK = ["timer-rotation", "anim-transform-easings", "pbr-default-light", "gltf-skin", "gltf-morph-targets", "texture-png-compose"];
const root = new URL("..", import.meta.url).pathname;
const out = process.argv[2] ?? join(root, "out/live-demo");
const assets = join(root, "conformance/cases/assets");
const files = readdirSync(assets);

rmSync(out, { recursive: true, force: true });
PICK.forEach((id, i) => {
  const c = cases.find((c) => c.id === id);
  if (!c) throw new Error(`no case ${id}`);
  const json = JSON.stringify(c.patch());
  const dir = join(out, `${i + 1}-${id}`);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "patch.json"), json);
  for (const f of files) if (json.includes(f)) copyFileSync(join(assets, f), join(dir, f));
});
console.log(`wrote ${PICK.length} patches to ${out}`);
