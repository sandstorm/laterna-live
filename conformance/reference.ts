// Renders reference frames with the original cables runtime in headless Chrome.
//   node conformance/reference.ts [--suite ops|corpus] [--only <id>]
import { join } from "node:path";
import { parseArgs } from "node:util";
import { paths } from "./lib/config.ts";
import { DEFAULT_FRAMES, DEFAULT_HEIGHT, DEFAULT_WIDTH } from "./lib/protocol.ts";
import { renderReference } from "./lib/reference.ts";
import { SUITES, suiteCases, type Suite } from "./lib/suites.ts";

const { values: args } = parseArgs({ options: { suite: { type: "string", multiple: true }, only: { type: "string" } } });
const suites = (args.suite ?? [...SUITES]) as Suite[];

for (const suite of suites) {
  for (const c of suiteCases(suite)) {
    if (args.only && c.id !== args.only) continue;
    const frames = (c.kind === "source" && c.frames) || DEFAULT_FRAMES;
    const r = await renderReference(c, join(paths.out, "reference", suite, c.id), DEFAULT_WIDTH, DEFAULT_HEIGHT, frames);
    const status = r.loaded && Object.keys(r.frames).length === frames.length ? "ok  " : "FAIL";
    console.log(`${status} ${suite}/${c.id}  ${Object.keys(r.frames).length} frames, ${new Set(r.opsUsed).size} op types, ${r.errors.length} messages, ${r.loadSeconds.toFixed(1)}s`);
  }
}
