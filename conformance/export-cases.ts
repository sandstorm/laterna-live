// Writes every op case (and the stress patches) as a plain cables patch JSON file into
// conformance/cases/patches, so they can be versioned, diffed and opened outside this suite.
//   node conformance/export-cases.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { cases } from "./cases/index.ts";
import { STRESS_SIZES, stressPatch } from "./cases/stress.ts";
import { paths } from "./lib/config.ts";
import { OpSource } from "./lib/opbuilder.ts";

const dir = join(paths.cases, "patches");
mkdirSync(dir, { recursive: true });
let ops: OpSource | null = null;
try { ops = new OpSource(paths.cablesSrc); } catch { /* without .deps the files just lack opIds */ }

function withOpIds(patch: any) {
  for (const op of patch.ops) {
    const id = ops?.has(op.objName) ? ops.meta(op.objName).id : undefined;
    if (id) op.opId = id;
  }
  return patch;
}

for (const c of cases) writeFileSync(join(dir, `${c.id}.json`), JSON.stringify(withOpIds(c.patch()), null, 1) + "\n");
for (const n of STRESS_SIZES) writeFileSync(join(dir, `stress-${n}.json`), JSON.stringify(withOpIds(stressPatch(n))) + "\n");
console.log(`wrote ${cases.length + STRESS_SIZES.length} patches to ${dir}`);
