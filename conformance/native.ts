// Runs a native player over every case that has a reference.
//   node conformance/native.ts [--suite ops|corpus] [--only <id>] [--player path]
//
// Any player works as long as it follows the CLI contract in PROTOCOL.md:
//   <player> list-ops
//   <player> render --patch <file> --out <dir> --width <w> --height <h> --frames <k,k,...> [--assets <dir>]
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { paths } from "./lib/config.ts";
import { DEFAULT_FRAMES, DEFAULT_HEIGHT, DEFAULT_WIDTH } from "./lib/protocol.ts";
import { SUITES, suiteCases, type Suite } from "./lib/suites.ts";

const { values: args } = parseArgs({ options: { suite: { type: "string", multiple: true }, only: { type: "string" }, player: { type: "string" } } });
const player = args.player ?? paths.player;
if (!existsSync(player)) throw new Error(`player not found: ${player} (run: mise run player:build)`);

const listed = spawnSync(player, ["list-ops"], { encoding: "utf8" });
if (listed.status !== 0) throw new Error("player list-ops failed:\n" + listed.stderr);
mkdirSync(join(paths.out, "native"), { recursive: true });
writeFileSync(join(paths.out, "native", "supported-ops.json"), listed.stdout);

for (const suite of (args.suite ?? [...SUITES]) as Suite[]) {
  for (const c of suiteCases(suite)) {
    if (args.only && c.id !== args.only) continue;
    const patch = join(paths.out, "reference", suite, c.id, "patch.json");
    if (!existsSync(patch)) {
      console.log(`skip ${suite}/${c.id}: no reference yet (run: mise r conformance:reference)`);
      continue;
    }
    const out = join(paths.out, "native", suite, c.id);
    rmSync(out, { recursive: true, force: true });
    mkdirSync(out, { recursive: true });
    // Exports size their own canvas (index.html CSS): render at whatever size the reference captured.
    const [width, height] = referenceSize(join(paths.out, "reference", suite, c.id)) ?? [DEFAULT_WIDTH, DEFAULT_HEIGHT];
    const cmd = ["render", "--patch", patch, "--out", out, "--width", String(width), "--height", String(height), "--frames", ((c.kind === "source" && c.frames) || DEFAULT_FRAMES).join(",")];
    if (c.kind === "export") cmd.push("--assets", c.dir);
    else if (c.assetsDir) cmd.push("--assets", c.assetsDir);
    const t0 = performance.now();
    const run = spawnSync(player, cmd, { encoding: "utf8", timeout: 120000 });
    const seconds = (performance.now() - t0) / 1000;
    writeFileSync(join(out, "run.json"), JSON.stringify({ command: [player, ...cmd], exitCode: run.status, signal: run.signal, seconds, stdout: run.stdout, stderr: run.stderr }, null, 1));
    console.log(`${run.status === 0 ? "ok  " : "FAIL"} ${suite}/${c.id}  ${seconds.toFixed(2)}s${run.status === 0 ? "" : "  " + (run.stderr || run.signal || "").trim().split("\n").pop()}`);
  }
}

/** Width and height of the first reference frame (PNG IHDR), if there is one. */
function referenceSize(dir: string): [number, number] | null {
  const png = readdirSync(dir).find((f) => /^frame_\d+\.png$/.test(f));
  if (!png) return null;
  const b = readFileSync(join(dir, png));
  // signature + IHDR; anything shorter is not a usable frame
  if (b.length < 24 || b.readUInt32BE(0) !== 0x89504e47) return null;
  const size: [number, number] = [b.readUInt32BE(16), b.readUInt32BE(20)];
  return size[0] > 0 && size[1] > 0 ? size : null;
}
