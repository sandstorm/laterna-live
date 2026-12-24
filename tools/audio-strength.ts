// How strongly each scene reacts to sound, and the audio gain that brings it to the strength of the others: the scene
// look's "audioGain" in the show's state.json, which the switcher applies before the scene's "audio" fader.
//
//   node tools/audio-strength.ts [<scene folders>...] [--show shows/showcase] [--sound <file>] [--sound-start <s>]
//        [--frames 240] [--levels 0.125,0.25,0.5,1,2,4,8] [--follow 0.01,0.25] [--by reaction|unrest] [--jobs 2]
//        [--out out/audio-strength] [--write]
//   mise r audio:strength -- --sound <club track> --sound-start 60
//
// Without scene folders: every scene of the show that hears sound (a patch with Ops.WebAudio ops, an ISF shader with
// an audio input). Without --sound: a made-up beat (kick, hi-hat, bass); a typical club track is the better reference.
// Needs laterna-render (mise r laterna:build). The show measures the same way itself: Setup → Show, "Audio gains" (player/crates/laterna-control-renders/src/audio_gains/). --write changes state.json: quit the show first (it writes its state back).
//
// The method. Each scene renders the same frames several times with laterna-render (small: 192 x 108, LED groups at
// the wall's 3:1), hearing the same stretch of the sound at different levels (its "audio" fader: 0, then --levels),
// with the show's attack and release (--follow). Everything but the sound is the same in every run (the clock, the random
// seed), so what differs from the run at level 0 is what the sound does.
// - reaction: the mean difference to the run at level 0, per pixel and colour channel, over all frames, in % of full
//   scale. It counts what the eye notices as "the sound does something", a change of brightness as much as a change of
//   shape. A scene the sound speeds up drifts from the silent run more and more; 4 s keep that in bounds.
// - unrest: how much more the picture changes from one frame to the next than in the silent run (% of full scale):
//   flicker, which a strong reaction to every FFT bin brings.
// The target is the median reaction at level 1 of the scenes that react (--by unrest: the median unrest, for scenes
// that should flicker alike). A scene's gain is the level at which its
// reaction meets the target, between the measured levels on a log scale (the analysers work in dB: a reaction does not
// grow in proportion to the level). The gain is measured without a gain set; --write replaces the one there.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, relative, resolve } from "node:path";
import { parseArgs } from "node:util";
import { paths } from "../conformance/lib/config.ts";
import { decodePng } from "../conformance/lib/png.ts";

const { values: a, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    show: { type: "string" },
    sound: { type: "string" },
    "sound-start": { type: "string", default: "0" },
    frames: { type: "string", default: "240" },
    levels: { type: "string", default: "0.125,0.25,0.5,1,2,4,8" },
    follow: { type: "string" },
    jobs: { type: "string", default: "2" },
    out: { type: "string", default: join(paths.out, "audio-strength") },
    by: { type: "string", default: "reaction" },
    write: { type: "boolean", default: false },
  },
});

/** below this reaction (% of full scale) at every level a scene does not react: no gain for it */
const REACTS = 0.05;
const FPS = 60;
const LEVELS = a.levels!.split(",").map(Number).sort((x, y) => x - y);
if (LEVELS.some((level) => !(level > 0)) || !LEVELS.includes(1)) throw new Error("--levels: numbers above 0, 1 among them");
const FRAMES = Number(a.frames);
if (a.by !== "reaction" && a.by !== "unrest") throw new Error("--by: reaction or unrest");
const BY = a.by as "reaction" | "unrest";

type Scene = { id: string; dir: string; file: string; size: [number, number] };

// ---- the scenes -------------------------------------------------------------------------------------------------

/** The file a folder shows (player/src/wiring/source_kinds.rs: patch.json, else image.glsl, else its first .fs). */
function sourceFile(dir: string): string | undefined {
  for (const name of ["patch.json", "image.glsl"]) if (existsSync(join(dir, name))) return join(dir, name);
  const fs = readdirSync(dir).filter((n) => n.endsWith(".fs")).sort();
  return fs.length ? join(dir, fs[0]) : undefined;
}

/** It hears sound: a patch with Web Audio ops, an ISF shader with an audio input. */
function hearsSound(file: string): boolean {
  const text = readFileSync(file, "utf8");
  if (file.endsWith("patch.json")) return text.includes('"Ops.WebAudio.');
  if (file.endsWith(".fs")) return /"TYPE"\s*:\s*"audio(FFT)?"/i.test(text);
  return false;
}

/** The show folder a scene folder is in: the nearest above it with show.json or state.json. */
function showOf(dir: string): string {
  for (let d = dirname(dir); d !== dirname(d); d = dirname(d)) if (existsSync(join(d, "show.json")) || existsSync(join(d, "state.json"))) return d;
  throw new Error(`${dir}: in no show folder (show.json or state.json above it)`);
}

function scene(show: string, dir: string): Scene | undefined {
  const file = sourceFile(dir);
  if (!file || !hearsSound(file)) return undefined;
  const id = relative(show, dir).split("\\").join("/");
  // the LED wall is 3:1 (768 x 256)
  const size: [number, number] = id.startsWith("led") ? [192, 64] : [192, 108];
  return { id, dir, file, size };
}

const show = resolve(a.show ?? (positionals.length ? showOf(resolve(positionals[0])) : join(paths.root, "shows/showcase")));
const dirs = positionals.length
  ? positionals.map((p) => resolve(p))
  : readdirSync(show).filter((g) => statSync(join(show, g)).isDirectory()).flatMap((g) => readdirSync(join(show, g)).map((s) => join(show, g, s))).filter((d) => statSync(d).isDirectory()).sort();
const scenes = dirs.map((d) => scene(show, d)).filter((s): s is Scene => !!s);
if (!scenes.length) throw new Error("no scene that hears sound among " + dirs.join(", "));
if (!existsSync(paths.render)) throw new Error(`laterna-render not found: ${paths.render} (run: mise r laterna:build)`);

const statePath = join(show, "state.json");
const state = existsSync(statePath) ? JSON.parse(readFileSync(statePath, "utf8")) : undefined;
const follow = a.follow ?? (state?.beat ? `${state.beat.attack ?? 0.01},${state.beat.release ?? 0.25}` : "0.01,0.25");

// ---- the sound --------------------------------------------------------------------------------------------------

/** A made-up beat at 124 BPM, 16-bit mono 48 kHz: a kick on every beat, an open hi-hat between, a bass line. */
function madeUpBeat(seconds: number): Buffer {
  const rate = 48000, n = seconds * rate, beat = 60 / 124;
  const samples = new Float32Array(n);
  let noise = 1;
  for (let k = 0; k < n; k++) {
    const t = k / rate, inBeat = t % beat, inHalf = (t + beat / 2) % beat;
    const kick = Math.sin(2 * Math.PI * (45 * inBeat + 60 * (1 - Math.exp(-inBeat * 25)))) * Math.exp(-inBeat * 9);
    noise = (noise * 1664525 + 1013904223) >>> 0;
    const hat = (noise / 2 ** 32 - 0.5) * Math.exp(-inHalf * 40) * 0.5;
    const notes = [55, 55, 65.4, 49];
    const bass = Math.sin(2 * Math.PI * notes[Math.floor(t / (2 * beat)) % 4] * t) * 0.3 * (1 - Math.exp(-inHalf * 30));
    samples[k] = Math.max(-1, Math.min(1, 0.6 * kick + hat + bass));
  }
  const data = Buffer.alloc(n * 2);
  samples.forEach((s, k) => data.writeInt16LE(Math.round(s * 32767), k * 2));
  const head = Buffer.alloc(44);
  head.write("RIFF", 0), head.writeUInt32LE(36 + data.length, 4), head.write("WAVEfmt ", 8), head.writeUInt32LE(16, 16);
  head.writeUInt16LE(1, 20), head.writeUInt16LE(1, 22), head.writeUInt32LE(rate, 24), head.writeUInt32LE(rate * 2, 28);
  head.writeUInt16LE(2, 32), head.writeUInt16LE(16, 34), head.write("data", 36), head.writeUInt32LE(data.length, 40);
  return Buffer.concat([head, data]);
}

mkdirSync(a.out!, { recursive: true });
let sound = a.sound ? resolve(a.sound) : join(a.out!, "made-up-beat.wav");
if (!a.sound) writeFileSync(sound, madeUpBeat(Math.ceil(FRAMES / FPS) + 1));

// ---- rendering and measuring ------------------------------------------------------------------------------------

/** The frames of `s` hearing the sound at `level`, RGBA each. */
function render(s: Scene, level: number): Promise<Uint8Array[]> {
  const out = mkdtempSync(join(tmpdir(), "audio-strength-"));
  const args = ["render", "--patch", s.file, "--out", out, "--width", String(s.size[0]), "--height", String(s.size[1]), "--frames", `1-${FRAMES}`,
    "--sound", sound, "--sound-start", a["sound-start"]!, "--audio-level", String(level), "--sound-follow", follow];
  return new Promise((done, fail) => {
    const p = spawn(paths.render, args, { stdio: ["ignore", "ignore", "pipe"] });
    let err = "";
    p.stderr.on("data", (d) => (err += d));
    p.on("close", (code) => {
      try {
        if (code !== 0) throw new Error(`${s.id} at ${level}: laterna-render failed\n${err}`);
        const frames = [];
        for (let k = 1; k <= FRAMES; k++) frames.push(decodePng(readFileSync(join(out, `frame_${String(k).padStart(4, "0")}.png`))).data);
        done(frames);
      } catch (e) {
        fail(e);
      } finally {
        rmSync(out, { recursive: true, force: true });
      }
    });
  });
}

/** The mean difference of two pictures, per pixel and colour channel (alpha left out), in % of full scale. */
function difference(x: Uint8Array, y: Uint8Array): number {
  let sum = 0;
  for (let i = 0; i < x.length; i += 4) sum += Math.abs(x[i] - y[i]) + Math.abs(x[i + 1] - y[i + 1]) + Math.abs(x[i + 2] - y[i + 2]);
  return (sum / ((x.length / 4) * 3 * 255)) * 100;
}

const mean = (v: number[]) => v.reduce((s, x) => s + x, 0) / Math.max(1, v.length);

/** How much a run changes from one frame to the next. */
const motion = (frames: Uint8Array[]) => mean(frames.slice(1).map((f, k) => difference(f, frames[k])));

type Measured = { id: string; reaction: Record<string, number>; unrest: Record<string, number> };

async function measure(s: Scene): Promise<Measured> {
  const silent = await render(s, 0);
  const still = motion(silent);
  const m: Measured = { id: s.id, reaction: {}, unrest: {} };
  for (const level of LEVELS) {
    const heard = await render(s, level);
    m.reaction[level] = mean(heard.map((f, k) => difference(f, silent[k])));
    m.unrest[level] = Math.max(0, motion(heard) - still);
  }
  process.stderr.write(`${s.id}: reaction ${m.reaction[1].toFixed(2)} %\n`);
  return m;
}

/** Runs `work` on every item, `jobs` at a time, in the items' order. */
async function pool<T, R>(items: T[], jobs: number, work: (t: T) => Promise<R>): Promise<R[]> {
  const results: R[] = new Array(items.length);
  let next = 0;
  const worker = async () => {
    while (next < items.length) {
      const k = next++;
      results[k] = await work(items[k]);
    }
  };
  await Promise.all(Array.from({ length: Math.max(1, jobs) }, worker));
  return results;
}

/** The level at which `reaction` (or unrest) meets `target`, between the measured levels on a log scale; beyond them the end. */
function gainFor(reaction: Record<string, number>, target: number): { gain: number; beyond?: "below" | "above" } {
  const points = LEVELS.map((level) => [Math.log2(level), reaction[level]]);
  if (target <= points[0][1]) return { gain: LEVELS[0], beyond: "below" };
  for (let k = 1; k < points.length; k++) {
    const [x0, y0] = points[k - 1], [x1, y1] = points[k];
    if (target <= y1 && y1 > y0) return { gain: 2 ** (x0 + ((target - y0) / (y1 - y0)) * (x1 - x0)) };
  }
  return { gain: LEVELS[LEVELS.length - 1], beyond: "above" };
}

// ---- the table --------------------------------------------------------------------------------------------------

const measured = await pool(scenes, Number(a.jobs), measure);
const reacting = measured.filter((m) => Math.max(...LEVELS.map((l) => m.reaction[l])) > REACTS);
const sorted = reacting.map((m) => m[BY][1]).sort((x, y) => x - y);
const target = sorted.length ? sorted[Math.floor((sorted.length - 1) / 2)] : 0;
const rows = measured
  .map((m) => {
    const reacts = reacting.includes(m);
    const { gain, beyond } = reacts ? gainFor(m[BY], target) : { gain: undefined, beyond: undefined };
    const now = state?.scenes?.[m.id]?.audioGain ?? 1;
    return { scene: m.id, reaction: m.reaction[1], unrest: m.unrest[1], gain: gain && Math.round(gain * 100) / 100, beyond, gainNow: now, reacts, byLevel: m.reaction, unrestByLevel: m.unrest };
  })
  .sort((x, y) => x.reaction - y.reaction);

writeFileSync(join(a.out!, "results.json"), JSON.stringify({ show, sound, soundStart: Number(a["sound-start"]), frames: FRAMES, follow, levels: LEVELS, by: BY, target, scenes: rows }, null, 2) + "\n");

const pad = (s: string, n: number) => s.padEnd(n);
const num = (x: number | undefined, d = 2) => (x === undefined ? "" : x.toFixed(d)).padStart(8);
console.log(`\nreaction and unrest at audio 1 (% of full scale); gain: to reach the median ${BY}, ${target.toFixed(2)}\n`);
console.log(pad("scene", 44) + "reaction".padStart(8) + "  unrest".padStart(8) + "    gain" + "     now");
for (const r of rows) {
  const gain = r.reacts ? (r.beyond === "below" ? "<" : r.beyond === "above" ? ">" : " ") + num(r.gain).trimStart().padStart(7) : "    none";
  console.log(pad(r.scene, 44) + num(r.reaction) + num(r.unrest) + gain + num(r.gainNow));
}
console.log(`\n${join(a.out!, "results.json")}`);
if (!a.sound) console.log("sound: a made-up beat. For the calibration that counts pass a typical club track: --sound <file> --sound-start <s past the intro>");

// ---- writing the gains ------------------------------------------------------------------------------------------

if (a.write) {
  if (!state) throw new Error(`${statePath}: no state.json to write the gains into`);
  state.scenes ??= {};
  for (const r of rows.filter((r) => r.gain !== undefined)) {
    const look = { ...(state.scenes[r.scene] ?? {}) };
    // within 3 % of 1: as it is
    if (Math.abs(r.gain! - 1) < 0.03) delete look.audioGain;
    else look.audioGain = r.gain;
    if (Object.keys(look).length) state.scenes[r.scene] = look;
    else delete state.scenes[r.scene];
  }
  writeFileSync(statePath, JSON.stringify(state, null, 2) + "\n");
  console.log(`gains written to ${statePath} (${basename(show)}: start the show again to use them)`);
}
