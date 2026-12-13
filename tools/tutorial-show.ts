// Generates tutorial/show: the lesson patches of the show-visuals tutorial (tutorial/README.md), one cables patch per
// lesson, in chapter folders, as a switcher show (show.json: an LED wall ME and a big-screen ME with keys).
//
//   node tools/tutorial-show.ts [<out dir>]      (mise r tutorial:show)
//
// Each lesson is built from cables core ops only (what you would drag into the editor), laid out top to bottom with
// Ops.Ui.Comment_v2 notes beside the parts they explain, so the patch reads like a page of the guide when opened in
// the editor (`cables-native live --show tutorial/show`, then "edit"). Values a show operator would change are patch
// variables (VarSetNumber_v2 / VarSetString_v2): they are the switcher's SEL controls. The show's layout.json (the
// operator's columns and values) is kept when regenerating.
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { EASE, PatchBuilder, type PortValue } from "../conformance/lib/patch.ts";

const root = new URL("..", import.meta.url).pathname;
const out = process.argv[2] || join(root, "tutorial/show");
const FONT = join(root, "shows/neoscon/29-key-text/SourceCodePro-Bold.otf");
const LOGO = join(root, "shows/neoscon/26-key-logo-neoscon/neoscon.png");

// ---- a lesson: a patch builder that lays its ops out in columns ----------------------------------------------------

const COL = 260, ROW = 70;

class Lesson {
  p = new PatchBuilder();
  #col = 0;
  #row = 0;
  /** files copied next to the patch: [source, name] */
  files: [string, string][] = [];

  /** the next ops go into column `col` from row `row` down */
  at(col: number, row: number): this {
    this.#col = col;
    this.#row = row;
    return this;
  }
  op(name: string, values: Record<string, PortValue> = {}): string {
    const id = this.p.op(name, values);
    (this.p.ops.at(-1) as any).uiAttribs = { translate: { x: this.#col * COL, y: this.#row * ROW } };
    this.#row++;
    return id;
  }
  /** a comment in the patch (two rows high per four lines of text) */
  note(title: string, text: string): this {
    this.op("Ops.Ui.Comment_v2", { title, text: text.trim().replace(/\n\s+/g, "\n") });
    this.#row += Math.ceil(text.split("\n").length / 4);
    return this;
  }
  link(from: string, outPort: string, to: string, inPort: string): this {
    this.p.link(from, outPort, to, inPort);
    return this;
  }
  animate(op: string, port: string, keys: [number, number, number?][], loop = 0): this {
    this.p.animate(op, port, keys as any, loop);
    return this;
  }
  /** a Sequence run by `trigger`: siblings hang off its "trigger 0..n" (returns it) */
  seq(trigger: [string, string]): string {
    const q = this.op("Ops.Trigger.Sequence");
    this.link(trigger[0], trigger[1], q, "exe");
    return q;
  }
  /** a x b x c (two Multiply ops); returns the second (out "result") */
  product(a: [string, string], b: [string, string], c: [string, string] | number): string {
    const m1 = this.op("Ops.Math.Multiply");
    const m2 = this.op("Ops.Math.Multiply", typeof c === "number" ? { number2: c } : {});
    this.link(a[0], a[1], m1, "number1").link(b[0], b[1], m1, "number2").link(m1, "result", m2, "number1");
    if (typeof c !== "number") this.link(c[0], c[1], m2, "number2");
    return m2;
  }
  /** a patch variable (an SEL control in the switcher) and an op reading it: returns the reader (out port "Value") */
  number(name: string, value: number): string {
    this.op("Ops.Vars.VarSetNumber_v2", { Value: value, Variable: name });
    return this.op("Ops.Vars.VarGetNumber_v2", { Variable: name });
  }
  text(name: string, value: string): string {
    this.op("Ops.Vars.VarSetString_v2", { Value: value, Variable: name });
    return this.op("Ops.Vars.VarGetString", { Variable: name });
  }
  json() {
    return this.p.json();
  }
}

/** MainLoop -> ClearColor (a dark blue-black, not pure black) -> Sequence; returns the sequence (out "trigger 0..") */
function start(L: Lesson, opts: { transparent?: boolean; clear?: [number, number, number] } = {}): string {
  L.at(0, 0);
  const ml = L.op("Ops.Gl.MainLoop_v2", opts.transparent ? { Transparent: true } : {});
  if (opts.transparent) {
    const seq = L.op("Ops.Trigger.Sequence");
    L.link(ml, "trigger", seq, "exe");
    return seq;
  }
  const [r, g, b] = opts.clear ?? [0.012, 0.012, 0.024];
  const cc = L.op("Ops.Gl.ClearColor", { r, g, b, a: 1 });
  const seq = L.op("Ops.Trigger.Sequence");
  L.link(ml, "trigger", cc, "render").link(cc, "trigger", seq, "exe");
  return seq;
}

/** Transform -> BasicMaterial -> mesh from `trigger`; returns {t, m, mesh} */
function shape(L: Lesson, trigger: [string, string], mesh: string, meshValues: Record<string, PortValue>, rgba: number[], tr: Record<string, PortValue> = {}) {
  const t = L.op("Ops.Graphics.Transform", tr);
  const m = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: rgba[0], g: rgba[1], b: rgba[2], a: rgba[3] ?? 1 });
  const s = L.op(mesh, meshValues);
  L.link(trigger[0], trigger[1], t, "render").link(t, "trigger", m, "render").link(m, "trigger", s, "render");
  return { t, m, mesh: s };
}

const CIRCLE = "Ops.Graphics.Meshes.Circle_v4";
const RECT = "Ops.Graphics.Meshes.Rectangle_v4";
const COMPOSE = "Ops.Gl.ImageCompose.ImageCompose_v4";
const FULL = "Ops.Gl.Meshes.FullscreenRectangle_v2";
const NAVY = [0x26 / 255, 0x22 / 255, 0x4b / 255];
const LILAC = [0xb8 / 255, 0xb7 / 255, 0xc4 / 255];

// ---- 1 basics --------------------------------------------------------------------------------------------------

function firstShape(): Lesson {
  const L = new Lesson();
  const seq = start(L);
  L.at(1, 0).note("1 · The main loop", `
    MainLoop fires its "trigger" every frame (50 times a second in the switcher).
    Everything linked below it runs each frame, top to bottom.
    ClearColor paints the frame first: a very dark blue, not pure black (see lesson 09).
    Sequence splits one trigger into several, run in order: trigger 0 first, then 1 ...`);
  L.at(0, 4);
  const size = L.number("size", 1);
  L.at(1, 4).note("2 · A variable = a control", `
    VarSetNumber holds a value under a name, VarGetNumber reads it anywhere in the patch.
    The switcher shows every patch variable in its SEL strip: change "size" there while the patch runs.`);
  L.at(0, 7);
  const a = shape(L, [seq, "trigger 0"], CIRCLE, { radius: 0.45, segments: 64 }, [0.15, 0.55, 1], { posX: -0.8 });
  L.at(2, 7);
  const b = shape(L, [seq, "trigger 1"], RECT, { width: 0.7, height: 0.7 }, [1, 0.35, 0.5], { posX: 0.8, rotZ: 45 });
  L.link(size, "Value", a.t, "scale").link(size, "Value", b.t, "scale");
  L.at(1, 11).note("3 · Draw something", `
    Transform -> Material -> Mesh: where, in which colour, what.
    The frame is 2.25 units high (y from -1.125 to 1.125); x goes as far as the format is wide (±2 at 16:9, ±3.4 on the LED wall).
    rotZ is in degrees. Set colours on the material explicitly: BasicMaterial picks random ones otherwise.
    Transforms NEST: whatever is triggered below a Transform (even below its mesh) moves with it. Shapes that are
    side by side therefore each hang off the Sequence, not off each other.`);
  return L;
}

function time(): Lesson {
  const L = new Lesson();
  const seq = start(L);
  L.at(1, 0).note("Time = speed in Hz", `
    A frequency says how often something repeats per second: 0.1 Hz = once every 10 s, 2 Hz = twice a second.
    SLOW (backgrounds, long talks): 0.01 - 0.2 Hz. Nobody should notice it moving, only that it is alive.
    FAST (accents, music): 1 - 4 Hz, or locked to the music's tempo: bpm / 60 Hz.`);
  // slow: breathing size
  L.at(0, 4);
  const slow = L.op("Ops.Anim.LFO_v4", { Frequency: 0.1, "Range Min": 0.7, "Range Max": 1.05 });
  const a = shape(L, [seq, "trigger 0"], CIRCLE, { radius: 0.55, segments: 96 }, [0.2, 0.25, 0.75], { posX: -1.1 });
  L.link(slow, "Result", a.t, "scale");
  L.at(0, 9).note("Slow: breathing", "LFO_v4 at 0.1 Hz scales the big circle between 0.7 and 1.05: one breath every 10 s.");
  // fast: bouncing dot
  L.at(2, 4);
  const fast = L.op("Ops.Anim.LFO_v4", { Frequency: 2, Waveform: "triangle", "Range Min": -0.45, "Range Max": 0.45 });
  const b = shape(L, [seq, "trigger 1"], CIRCLE, { radius: 0.12, segments: 48 }, [1, 0.55, 0.2], { posX: 0.4 });
  L.link(fast, "Result", b.t, "posY");
  L.at(2, 9).note("Fast: bouncing", "A triangle LFO at 2 Hz moves the small dot up and down twice a second.");
  // constant rotation from a timer
  L.at(3, 4);
  const timer = L.op("Ops.Anim.Timer_v2");
  const deg = L.op("Ops.Math.Multiply", { number2: 36 });
  const c = shape(L, [seq, "trigger 2"], RECT, { width: 0.5, height: 0.5 }, [0.9, 0.9, 1, 0.9], { posX: 1.3 });
  L.link(timer, "Time", deg, "number1").link(deg, "result", c.t, "rotZ");
  L.at(3, 10).note("Steady: a timer", "Timer_v2 counts seconds; times 36 = degrees: one turn every 10 s. A timer never jumps back, an LFO swings.");
  return L;
}

function textureStack(): Lesson {
  const L = new Lesson();
  const seq = start(L);
  L.at(1, 0).note("Textures are layers", `
    ImageCompose is a canvas in GPU memory: each effect linked below it paints a layer onto it, with a blend mode, like in Photoshop.
    Its "texture_out" is the result; FullscreenRectangle draws it over the whole frame.
    Most backgrounds are this: a gradient, some noise, a colour pass.`);
  L.at(0, 4);
  const ic = L.op(COMPOSE);
  const grad = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "Radial", Pos: 0.45, Width: 1.2, r: 0.3, g: 0.2, b: 0.75, r2: 0.08, g2: 0.06, b2: 0.2, r3: 0.01, g3: 0.01, b3: 0.03 });
  const noise = L.op("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", { scale: 3, Harmonics: "3", Amount: 0.55, "Blend Mode": "multiply" });
  L.link(ic, "Next", grad, "Render").link(grad, "Next", noise, "render");
  L.at(1, 5);
  const timer = L.op("Ops.Anim.Timer_v2");
  const slow = L.op("Ops.Math.Multiply", { number2: 0.15 });
  L.link(timer, "Time", slow, "number1").link(slow, "result", noise, "time");
  L.at(2, 4).note("Layer 1 · Gradient", "Radial: violet in the middle, almost black at the edges.");
  L.at(2, 6).note("Layer 2 · Noise", "SimplexNoise multiplied over it (blend mode multiply, amount 0.55): darker patches drifting with time x 0.15.");
  L.at(0, 9);
  const full = L.op(FULL);
  L.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", full, "render").link(ic, "texture_out", full, "Texture");
  L.at(1, 9).note("Draw it", "Sequence trigger 0 renders the texture, trigger 1 draws it full screen.");
  return L;
}

// ---- 2 dynamics ------------------------------------------------------------------------------------------------

function slowBackground(): Lesson {
  const L = new Lesson();
  const seq = start(L);
  L.at(1, 0).note("SLOW: a background for a whole talk", `
    Rules: nothing catches the eye; changes take 20 - 60 s; the brightest part stays dark (the speaker is the light).
    Two noise layers at different speeds and scales feel organic; one alone looks mechanical.
    Grain hides banding: 8-bit gradients show steps on large dark screens and projectors.
    The vignette darkens the edges, where projector light spills onto the stage.`);
  L.at(0, 5);
  const speed = L.number("speed", 0.03);
  const timer = L.op("Ops.Anim.Timer_v2");
  const t1 = L.op("Ops.Math.Multiply");
  const t2 = L.op("Ops.Math.Multiply", { number2: 1.7 });
  L.link(timer, "Time", t1, "number1").link(speed, "Value", t1, "number2").link(t1, "result", t2, "number1");
  L.at(1, 5).note("speed", "The SEL control: 0.03 = the noise field drifts by its own size in about a minute.");
  L.at(2, 0);
  const ic = L.op(COMPOSE);
  const grad = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "XY", Pos: 0.5, r: NAVY[0] * 0.5, g: NAVY[1] * 0.5, b: NAVY[2] * 0.6, r2: NAVY[0], g2: NAVY[1], b2: NAVY[2], r3: 0.02, g3: 0.02, b3: 0.05, "color space": "Oklab" });
  const big = L.op("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", { scale: 1.6, Harmonics: "3", Amount: 0.7, "Blend Mode": "softlight" });
  const small = L.op("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", { scale: 4, Harmonics: "2", Amount: 0.12, "Blend Mode": "screen", x: 3.1, y: 7.3 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.05, Speed: 5, "Blend Mode": "normal" });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.25, Sharp: 0.3, Strength: 0.85, Aspect: 0.5625, "Blend Mode": "normal" });
  L.link(ic, "Next", grad, "Render").link(grad, "Next", big, "render").link(big, "trigger", small, "render").link(small, "trigger", grain, "Render").link(grain, "Next", vig, "Render");
  L.link(t1, "result", big, "time").link(t2, "result", small, "time");
  L.at(3, 1).note("Gradient", "NavY of NeosCon, diagonal, in Oklab (smoother colour steps than RGB).");
  L.at(3, 2).note("Big noise, softlight", "Slow cloudy light and shadow.");
  L.at(3, 3).note("Small noise, screen", "A faint second layer, 1.7 x faster: depth.");
  L.at(3, 4).note("Grain", "5 % animated grain against banding. You do not see it; you see the missing steps.");
  L.at(3, 5).note("Vignette", "Darker edges. Aspect 0.5625 = 9 / 16 keeps it round on a 16:9 screen.");
  L.at(2, 7);
  const full = L.op(FULL);
  L.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", full, "render").link(ic, "texture_out", full, "Texture");
  return L;
}

function fastHits(): Lesson {
  const L = new Lesson();
  const seq = start(L, { clear: [0, 0, 0] });
  L.at(1, 0).note("FAST: hits on the beat", `
    A hit is an envelope: it jumps up (attack, instant) and decays (150 - 500 ms). Fast things read as music.
    Here an Interval fires on every beat of "bpm"; each beat picks a random place and restarts the decay.
    SAFETY: never more than 3 full-screen flashes a second (photosensitive epilepsy). Keep flashes small or partial, like these.`);
  L.at(0, 4);
  const bpm = L.number("bpm", 120);
  const ms = L.op("Ops.Math.Divide", { number1: 60000 });
  const beat = L.op("Ops.Trigger.Interval");
  L.link(bpm, "Value", ms, "number2").link(ms, "result", beat, "interval");
  L.at(1, 4).note("bpm -> ms", "60000 / bpm = milliseconds per beat (500 ms at 120 bpm): Interval's period.");
  L.at(0, 8);
  const rx = L.op("Ops.Math.TriggerRandomNumber_v2", { min: -1.6, max: 1.6 });
  const ry = L.op("Ops.Math.TriggerRandomNumber_v2", { min: -0.8, max: 0.8 });
  L.link(beat, "trigger", rx, "Generate").link(rx, "next", ry, "Generate");
  L.at(2, 4);
  const env = L.op("Ops.Anim.SimpleAnim_v2", { start: 1, end: 0, duration: 0.35, "Wait for Reset": false });
  L.link(seq, "trigger 0", env, "exe").link(ry, "next", env, "reset");
  L.at(3, 4).note("The envelope", "SimpleAnim_v2 runs 1 -> 0 in 0.35 s each time it is reset (on the beat): size and opacity of the hit.");
  L.at(2, 6);
  const hit = shape(L, [env, "Next"], CIRCLE, { radius: 0.3, innerRadius: 0.75, segments: 64 }, [1, 0.85, 0.6]);
  L.link(rx, "result", hit.t, "posX").link(ry, "result", hit.t, "posY").link(env, "result", hit.m, "a");
  const grow = L.op("Ops.Math.MapRange", { "old min": 1, "old max": 0, "new min": 0.6, "new max": 1.6 });
  L.link(env, "result", grow, "value").link(grow, "result", hit.t, "scale");
  L.at(3, 7).note("Ring", "A ring that grows while it fades: the eye reads one hit, not a blink.");
  return L;
}

// ---- 3 audio ---------------------------------------------------------------------------------------------------

/** AudioInput_v3 -> AudioAnalyzer_v2, analysed every frame from `trigger`; returns the analyzer */
function audio(L: Lesson, trigger: [string, string], values: Record<string, PortValue> = {}): string {
  const input = L.op("Ops.WebAudio.AudioInput_v3");
  const an = L.op("Ops.WebAudio.AudioAnalyzer_v2", values);
  L.link(input, "Audio Out", an, "Audio In").link(trigger[0], trigger[1], an, "Trigger In");
  return an;
}

function audioLevel(): Lesson {
  const L = new Lesson();
  const seq = start(L);
  L.at(1, 0).note("How loud is it?", `
    AudioInput_v3 is the machine's audio input (the switcher's default input device); AudioAnalyzer_v2 measures it every frame.
    RMS Volume is the loudness (0 = silence). Raw it jitters: Smooth with a fast rise and a slow fall is what our eyes expect from light.`);
  L.at(0, 4);
  const an = audio(L, [seq, "trigger 0"], { "FFT size": 1024, Smoothing: 0.5 });
  const gain = L.number("gain", 4);
  const amp = L.op("Ops.Math.Multiply");
  L.link(an, "RMS Volume", amp, "number1").link(gain, "Value", amp, "number2");
  const smooth = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 1.5, "Dec factor": 12 });
  L.link(an, "Trigger Out", smooth, "Update").link(amp, "result", smooth, "Value");
  L.at(1, 6).note("gain", "The SEL control: how much the level counts. Set it at the sound check, with the real PA, not in the office.");
  L.at(1, 8).note("Smooth", "Inc factor 1.5 = follows a rise almost at once; Dec factor 12 = falls back slowly. (Higher factor = slower.)");
  L.at(0, 10);
  const size = L.op("Ops.Math.MapRange", { "old min": 0, "old max": 1, "new min": 0.35, "new max": 1.4 });
  L.link(smooth, "Result", size, "value");
  const viz = L.op("Ops.Ui.VizNumber");
  L.link(smooth, "Result", viz, "Number");
  L.at(0, 12);
  const both = L.seq([smooth, "Next"]);
  const glow = shape(L, [both, "trigger 0"], CIRCLE, { radius: 0.6, segments: 96 }, [0.25, 0.3, 1, 0.25]);
  const core = shape(L, [both, "trigger 1"], CIRCLE, { radius: 0.32, segments: 96 }, [0.75, 0.8, 1]);
  L.link(size, "result", glow.t, "scale").link(size, "result", core.t, "scale");
  L.at(1, 12).note("Draw", "A soft halo and a core, both scaled by the level: silence = a small calm circle (a good state for pauses).");
  return L;
}

function bassAndBeat(): Lesson {
  const L = new Lesson();
  const seq = start(L, { clear: [0, 0, 0] });
  L.at(1, 0).note("Bass, highs and the beat", `
    The FFT Array splits the sound into bands: index 0 is the lowest. At FFT size 1024 (48 kHz) each index is 47 Hz wide:
    index 2 = ~100 Hz (kick drum, bass), index 200 = ~9 kHz (hi-hats).
    A beat is the bass jumping above its own recent average. Comparing with the average (not a fixed level) works for quiet and loud songs alike.`);
  L.at(0, 4);
  const an = audio(L, [seq, "trigger 0"], { "FFT size": 1024, Smoothing: 0.3 });
  const bassRaw = L.op("Ops.Array.ArrayGetNumber", { index: 2 });
  const bass = L.op("Ops.Math.Divide", { number2: 255 });
  L.link(an, "FFT Array", bassRaw, "array").link(bassRaw, "value", bass, "number1");
  const avg = L.op("Ops.Anim.Smooth", { "Inc factor": 30 });
  L.link(an, "Trigger Out", avg, "Update").link(bass, "result", avg, "Value");
  L.at(1, 6).note("bass / average", "The level at ~100 Hz (0..1), and the same smoothed over about a second.");
  L.at(0, 9);
  const threshold = L.number("threshold", 0.12);
  const above = L.op("Ops.Math.Sum");
  const isBeat = L.op("Ops.Math.Compare.GreaterThan");
  const onBeat = L.op("Ops.Boolean.TriggerChangedTrue");
  L.link(avg, "Result", above, "number1").link(threshold, "Value", above, "number2");
  L.link(bass, "result", isBeat, "number1").link(above, "result", isBeat, "number2").link(isBeat, "result", onBeat, "Value");
  L.at(1, 10).note("beat", "bass > average + threshold, and TriggerChangedTrue fires once when that becomes true. threshold is an SEL control: lower = more beats.");
  // the flash: a dim full-frame wash
  L.at(2, 4);
  const env = L.op("Ops.Anim.SimpleAnim_v2", { start: 1, end: 0, duration: 0.4, "Wait for Reset": false });
  L.link(avg, "Next", env, "exe").link(onBeat, "Next", env, "reset");
  const dim = L.op("Ops.Math.Multiply", { number2: 0.18 });
  L.link(env, "result", dim, "number1");
  const layers = L.seq([env, "Next"]);
  const wash = shape(L, [layers, "trigger 0"], RECT, { width: 8, height: 3 }, [0.35, 0.2, 0.9]);
  L.link(dim, "result", wash.m, "a");
  L.at(3, 5).note("Flash on the beat", "A full-frame violet wash at 18 % that decays in 0.4 s: a pulse, not a strobe.");
  // the bass ring
  L.at(2, 10);
  const bsm = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 1, "Dec factor": 6 });
  L.link(layers, "trigger 1", bsm, "Update").link(bass, "result", bsm, "Value");
  const radius = L.op("Ops.Math.MapRange", { "new min": 0.5, "new max": 1.5 });
  L.link(bsm, "Result", radius, "value");
  const ring = shape(L, [bsm, "Next"], CIRCLE, { radius: 0.5, innerRadius: 0.92, segments: 128 }, [0.85, 0.85, 1]);
  L.link(radius, "result", ring.t, "scale");
  // the highs: sparkle size
  const hiRaw = L.op("Ops.Array.ArrayGetNumber", { index: 200 });
  const hi = L.op("Ops.Math.MapRange", { "old min": 0, "old max": 160, "new min": 0, "new max": 0.12 });
  L.link(an, "FFT Array", hiRaw, "array").link(hiRaw, "value", hi, "value");
  const spark = shape(L, [layers, "trigger 2"], CIRCLE, { radius: 1, segments: 24 }, [1, 1, 1]);
  L.link(hi, "result", spark.t, "scale");
  L.at(3, 11).note("Bass ring, hi-hat dot", "The ring breathes with the bass (fast rise, slower fall); the dot in the middle flickers with the highs.");
  return L;
}

const SPECTRUM_FRAG = `IN vec2 texCoord;
UNI sampler2D fft;
UNI float bars; // range 8 128
UNI float gain; // range 0 4
UNI float mirror; // range 0 1
UNI float idle; // range 0 0.3
UNI float time; // hidden
UNI vec3 colLow; // color
UNI vec3 colHigh; // color

void main()
{
    // the spectrum's lower half (the musical part), as bars; mirrored around the middle
    float x = texCoord.x;
    if (mirror > 0.5) x = abs(x * 2.0 - 1.0);
    float bar = floor(x * bars) / bars;
    // the FFT values are 0 .. 255 (a float texture): scaled here, per pixel, instead of in an array op on the CPU
    float level = clamp(texture(fft, vec2(pow(bar, 1.6) * 0.5 + 0.002, 0.5)).r / 255.0 * gain, 0.0, 1.0);
    // silence is not black: a low shimmer keeps the screen alive in pauses
    level = max(level, idle * (0.6 + 0.4 * sin(time * 1.3 + bar * 17.0)));
    float inBar = step(0.15 / bars, fract(x * bars) / bars);
    float y = abs(texCoord.y - 0.5) * 2.0;
    float on = step(y, level) * inBar;
    vec3 col = mix(colLow, colHigh, y);
    outColor = vec4(col * on, 1.0);
}`;

function spectrumShader(): Lesson {
  const L = new Lesson();
  const seq = start(L, { clear: [0, 0, 0] });
  L.at(1, 0).note("Your own shader, with controls", `
    ArrayToTexture_v2 turns the FFT array into a texture (one row); a CustomShader_v2 reads it. The whole picture is one GPU pass:
    every pixel runs the shader at once, the CPU only uploads 512 numbers.
    The shader's uniforms become ports and, unlinked, SEL controls in the switcher. Comments on their lines set the control:
    // range 8 128 (a slider), // color (a colour picker), // hidden (no control).
    "idle" keeps a low shimmer in silence: a black screen during a pause looks broken.`);
  L.at(0, 4);
  const an = audio(L, [seq, "trigger 0"], { "FFT size": 1024, Smoothing: 0.7 });
  const tex = L.op("Ops.Gl.ArrayToTexture_v2", { "Source Structure": "MONO", Size: "Row", Filter: "linear" });
  L.link(an, "FFT Array", tex, "array").link(an, "Trigger Out", tex, "Update");
  L.at(1, 6).note("Raw values to the GPU", "The FFT array (0 .. 255) goes into the texture as it is (a float texture); the shader scales it. Every array op in between would loop over all values on the CPU each frame.");
  L.at(0, 9);
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": SPECTRUM_FRAG, bars: 48, gain: 1.6, mirror: 1, idle: 0.08, "colLow X": 0.2, "colLow Y": 0.3, "colLow Z": 1, "colHigh X": 1, "colHigh Y": 0.35, "colHigh Z": 0.6 });
  const full = L.op(FULL);
  L.link(tex, "Next", sh, "render").link(sh, "trigger", full, "render").link(tex, "Texture out", sh, "fft").link(timer, "Time", sh, "time");
  L.at(1, 9).note("The shader", "Open it (Fragment Code): bars, gain, mirror and the two colours are its uniforms. Edit the code in the editor; the switcher reloads on save.");
  return L;
}

// ---- 4 rooms & walls -------------------------------------------------------------------------------------------

function darkRoom(): Lesson {
  const L = new Lesson();
  const seq = start(L, { clear: [0, 0, 0] });
  L.at(1, 0).note("Dark rooms: light is precious", `
    In a dark hall the screen is the brightest thing. Big bright areas blind the audience and wash out the stage.
    Budget: most of the frame dark, the light in thin lines and small shapes; let them glow instead of making them big.
    Glow = the picture blurred, added on top of itself (blend mode add). Thin + glow looks bright but stays dark.`);
  // lines drawn into a texture
  L.at(0, 4);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { filter: "linear" });
  const timer = L.op("Ops.Anim.Timer_v2");
  const rot = L.op("Ops.Math.Multiply", { number2: 4 });
  L.link(seq, "trigger 0", rtt, "render").link(timer, "Time", rot, "number1");
  const black = L.op("Ops.Gl.ClearColor", { r: 0, g: 0, b: 0, a: 1 });
  L.link(rtt, "trigger", black, "render");
  const lines = L.seq([black, "trigger"]);
  for (let k = 0; k < 5; k++) {
    L.at(0, 8 + k * 4);
    const s = shape(L, [lines, `trigger ${k}`], RECT, { width: 5, height: 0.012 }, [0.55 + 0.1 * k, 0.5, 1], { posY: -0.5 + k * 0.25 });
    const off = L.op("Ops.Math.Sum", { number2: k * 9 - 18 });
    L.link(rot, "result", off, "number1").link(off, "result", s.t, "rotZ");
  }
  L.at(1, 4).note("1 · Thin lines", "Five lines, 0.012 units thick (~6 px at 1080p), slowly turning, drawn into a texture (RenderToTexture_v3) on opaque black: on a transparent texture the blurred glow would turn transparent too and vanish when added. Each line hangs off the Sequence (transforms nest).");
  // glow
  L.at(2, 4);
  const small = L.op(COMPOSE, { Size: "Manual", Width: 480, Height: 270 });
  const blur = L.op("Ops.Gl.ImageCompose.Blur", { amount: 6 });
  const boost = L.op("Ops.Gl.ImageCompose.Math.RgbMath", { Operation: "c*x", r: 3, g: 3, b: 3 });
  L.link(rtt, "texture", small, "Base Texture").link(small, "Next", blur, "render").link(blur, "trigger", boost, "Render");
  L.at(3, 4).note("2 · Glow", "A copy of the lines at a quarter of the size (480 x 270), blurred (amount 6 there = 24 at full size) and made 3 x brighter (RgbMath c*x): the halo. A blur costs pixels x radius: at quarter size it is 1/16 of the pixels and 1/4 of the radius, ~60 x cheaper, and a halo has no detail to lose.");
  L.at(2, 8);
  const ic = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: "add" });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.1, Sharp: 0.5, Strength: 1, Aspect: 0.5625 });
  L.link(rtt, "texture", ic, "Base Texture").link(ic, "Next", add, "render").link(add, "trigger", vig, "Render").link(small, "texture_out", add, "Image");
  L.at(3, 8).note("3 · Sharp + glow, vignette", "The sharp lines with the glow added on top (blend mode add): a bright core in a soft halo. Then the edges black: no light spills on the stage's edges.");
  L.at(2, 12);
  const full = L.op(FULL);
  L.link(seq, "trigger 1", small, "Render").link(seq, "trigger 2", ic, "Render").link(seq, "trigger 3", full, "render").link(ic, "texture_out", full, "Texture");
  return L;
}

function ledWall(): Lesson {
  const L = new Lesson();
  const seq = start(L, { clear: [0, 0, 0] });
  L.at(1, 0).note("LED walls: every pixel counts", `
    The NeosCon wall: 3 panels of 256 x 256 = 768 x 256 pixels (the LED ME). Fine detail turns into noise there, and cameras film moire on thin lines.
    Render small on purpose: this ImageCompose is 96 x 32 (one LED block = 8 x 8 pixels), drawn up with filter "nearest": crisp blocks.
    LEDs are very bright and their black is real black: use saturated colours, keep the maximum at 60 - 80 %, leave black space.`);
  L.at(0, 5);
  const timer = L.op("Ops.Anim.Timer_v2");
  const t = L.op("Ops.Math.Multiply", { number2: 0.25 });
  L.link(timer, "Time", t, "number1");
  L.at(0, 7);
  const ic = L.op(COMPOSE, { Size: "Manual", Width: 96, Height: 32, Filter: "nearest" });
  const grad = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "X", r: 0, g: 0.55, b: 0.75, r2: 0.75, g2: 0.05, b2: 0.45, r3: 0.8, g3: 0.35, b3: 0 });
  const noise = L.op("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", { scale: 2.5, Harmonics: "2", "Blend Mode": "multiply" });
  const stripes = L.op("Ops.Gl.ImageCompose.Stripes_v4", { Num: 9, Width: 0.45, Rotate: 0.12, r: 0, g: 0, b: 0, Amount: 1, "Blend Mode": "normal" });
  L.link(ic, "Next", grad, "Render").link(grad, "Next", noise, "render").link(noise, "trigger", stripes, "Render").link(t, "result", noise, "time").link(t, "result", stripes, "Offset");
  L.at(1, 7).note("Pattern", "A saturated gradient (cyan, magenta, orange at 75 - 80 %), noise multiplied over it, black stripes cut gaps: bold shapes, slowly sliding, half the wall dark.");
  // panel guide
  L.at(0, 12);
  const panels = L.number("panels", 0);
  const grid = L.op("Ops.Gl.ImageCompose.GridTexture_v2", { "Cells X": 3, "Cells Y": 1, "Line thickness X": 0.03, "Line thickness Y": 0.06, "Line red": 0, "Line green": 1, "Line Blue": 0 });
  L.link(stripes, "trigger", grid, "render").link(panels, "Value", grid, "Amount");
  L.at(1, 12).note("panels", "SEL control: 1 shows the three panels' borders in green. Check the mapping on the real wall before the show.");
  L.at(0, 16);
  const full = L.op(FULL, { Scale: "Stretch" });
  L.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", full, "render").link(ic, "texture_out", full, "Texture");
  L.at(1, 16).note("Stretch", "FullscreenRectangle with Scale Stretch: the 96 x 32 texture fills the 768 x 256 wall exactly (3:1 both).");
  return L;
}

// ---- 5 keys: lower thirds and logos ----------------------------------------------------------------------------

/** the out animation every key here uses: VarSetNumber outSeconds and a BoolAnim on onAir; returns the BoolAnim */
function outAnimation(L: Lesson, trigger: [string, string], seconds: number): string {
  L.op("Ops.Vars.VarSetNumber_v2", { Value: seconds, Variable: "outSeconds" });
  L.op("Ops.Vars.VarSetNumber_v2", { Value: 1, Variable: "onAir" });
  const onAir = L.op("Ops.Vars.VarGetNumber_v2", { Variable: "onAir" });
  const out = L.op("Ops.Anim.BoolAnim", { duration: seconds, Direction: "Only False", easing: "Cubic In" });
  L.link(trigger[0], trigger[1], out, "exe").link(onAir, "Value", out, "bool");
  return out;
}

function lowerThird(): Lesson {
  const L = new Lesson();
  L.files.push([FONT, "SourceCodePro-Bold.otf"]);
  const seq = start(L, { transparent: true });
  L.at(1, 0).note("A lower third (Bauchbinde) as a key", `
    MainLoop with Transparent on: what the patch draws is laid over the program, keyed by its alpha. Name the folder lt-... or key-... and it shows on the KEY rows.
    IN: keyframes on the timeline. The switcher restarts the patch each time it goes on air, so the timeline plays from 0 every time.
    OUT: the patch sets outSeconds (0.6) and reads onAir; when it goes off air the switcher sets onAir to 0 and waits 0.6 s for the patch to animate out.
    TEXT: the variables name and role are text fields in SEL: type the speaker's name during the show.`);
  L.at(0, 6);
  L.op("Ops.Html.FontFile_v2", { file: "SourceCodePro-Bold.otf", family: "SourceCodePro" });
  const out = outAnimation(L, [seq, "trigger 0"], 0.6);
  L.at(1, 7).note("Out", "BoolAnim: 1 while on air, 1 -> 0 in 0.6 s (cubic in) once onAir becomes 0. Everything below is multiplied by it.");
  // keyframed values (Number ops with animated "value")
  L.at(2, 0);
  const barIn = L.op("Ops.Number.Number");
  const nameIn = L.op("Ops.Number.Number");
  const roleIn = L.op("Ops.Number.Number");
  L.animate(barIn, "value", [[0, 0], [0.5, 1, EASE.expoOut]]);
  L.animate(nameIn, "value", [[0, 0], [0.25, 0], [0.75, 1, EASE.cubicOut]]);
  L.animate(roleIn, "value", [[0, 0], [0.5, 0], [0.95, 1, EASE.cubicOut]]);
  L.at(3, 0).note("In: keyframes", `
    Three Number ops whose "value" is animated (the editor's timeline, keyframe icon on the port):
    bar 0 -> 1 in 0.5 s (expo out), name from 0.25 s, role from 0.5 s: a staggered entrance reads calmer than all at once.`);
  // the bar: width = in x out
  L.at(2, 4);
  const barW = L.product([barIn, "result"], [out, "value"], 1.9);
  const parts = L.seq([out, "trigger"]);
  const bar = shape(L, [parts, "trigger 0"], RECT, { width: 0, height: 0.32, "pivot x": "left", "pivot y": "bottom" }, [NAVY[0], NAVY[1], NAVY[2], 0.92], { posX: -1.8, posY: -0.95 });
  L.link(barW, "result", bar.mesh, "width");
  const accent = shape(L, [parts, "trigger 1"], RECT, { width: 0.025, height: 0.32, "pivot x": "left", "pivot y": "bottom" }, [1, 0.42, 0.33], { posX: -1.8, posY: -0.95 });
  L.link(out, "value", accent.m, "a");
  L.at(3, 4).note("Bar", "A navy bar growing from the left (pivot left), an orange accent edge. Its width is in x out x 1.9.");
  // texts
  const text = (variable: string, value: string, y: number, h: number, rgb: number[], inOp: string, after: [string, string], col: number) => {
    L.at(col, 11);
    const v = L.text(variable, value);
    const tt = L.op("Ops.Gl.Textures.TextTexture_v6", { "Draw Mesh": false, font: "SourceCodePro", weight: "bold", fontSize: 100, align: "left", "background A": 0, filter: "mipmap" });
    L.link(v, "Value", tt, "text");
    const w = L.op("Ops.Math.Multiply", { number2: h });
    L.link(tt, "Aspect", w, "number1");
    const slide = L.op("Ops.Math.MapRange", { "new min": -1.95, "new max": -1.7 });
    const alpha = L.op("Ops.Math.Multiply");
    L.link(inOp, "result", slide, "value").link(inOp, "result", alpha, "number1").link(out, "value", alpha, "number2");
    L.link(after[0], after[1], tt, "Render");
    const s = shape(L, [tt, "Next"], RECT, { width: 1, height: h, "pivot x": "left", "pivot y": "bottom" }, [rgb[0], rgb[1], rgb[2], 1], { posY: y });
    L.p.ops.find((o) => o.id === s.m)!.portsIn.push({ name: "colorizeTexture", value: true });
    L.link(tt, "texture", s.m, "texture").link(w, "result", s.mesh, "width").link(slide, "result", s.t, "posX").link(alpha, "result", s.m, "a");
    return s;
  };
  text("name", "Ada Lovelace", -0.8, 0.15, [1, 1, 1], nameIn, [parts, "trigger 2"], 2);
  text("role", "Analytical Engines", -0.93, 0.1, LILAC, roleIn, [parts, "trigger 3"], 4);
  L.at(3, 11).note("Texts", `
    TextTexture_v6 renders the variable into a texture (Draw Mesh off) when its Render is triggered: link it into the frame's trigger chain, or it stays empty.
    Text is drawn on the CPU and uploaded, but only when the text changes: animate its rectangle (position, width, alpha), which costs the GPU nothing, never the text itself.
    A rectangle as wide as the text's aspect x its height shows it, pivot left.
    Each slides in from the left (MapRange of its keyframe value) and fades with in x out.`);
  return L;
}

function logoBug(): Lesson {
  const L = new Lesson();
  L.files.push([LOGO, "logo.png"]);
  const seq = start(L, { transparent: true });
  L.at(1, 0).note("A logo bug (corner logo)", `
    Texture_v3 loads logo.png; in the switcher its File is an image control: pick another image from this folder or the show's images/ folder, or upload one from the iPad.
    IN: a keyframed scale with "back out" easing (overshoots, then settles). WHILE ON: a very slow LFO, 1.5 % breathing.
    OUT: as in the lower third (outSeconds 0.4).`);
  L.at(0, 5);
  const out = outAnimation(L, [seq, "trigger 0"], 0.4);
  L.at(2, 0);
  const pop = L.op("Ops.Number.Number");
  L.animate(pop, "value", [[0, 0], [0.7, 1, EASE.backOut]]);
  const breathe = L.op("Ops.Anim.LFO_v4", { Frequency: 0.05, "Range Min": 0.985, "Range Max": 1.015 });
  const scale = L.product([pop, "result"], [breathe, "Result"], [out, "value"]);
  L.at(3, 0).note("Scale", "keyframes x LFO x out.");
  L.at(2, 5);
  const tex = L.op("Ops.Gl.Texture_v3", { File: "logo.png", Filter: "mipmap", Wrap: "clamp to edge" });
  const w = L.op("Ops.Math.Multiply", { number2: 0.22 });
  L.link(tex, "Aspect Ratio", w, "number1");
  const parts = L.seq([out, "trigger"]);
  L.at(0, 8);
  const plate = shape(L, [parts, "trigger 0"], RECT, { width: 1, height: 0.3, "pivot x": "right", "pivot y": "top" }, [0.96, 0.96, 0.98], { posX: 1.89, posY: 1.04 });
  const plateW = L.op("Ops.Math.Sum", { number2: 0.08 });
  const plateA = L.op("Ops.Math.Multiply", { number2: 0.9 });
  L.link(w, "result", plateW, "number1").link(plateW, "result", plate.mesh, "width").link(scale, "result", plate.t, "scale");
  L.link(out, "value", plateA, "number1").link(plateA, "result", plate.m, "a");
  L.at(1, 8).note("Plate", "A light plate, 0.04 larger on every side, at 90 %: a dark logo stays readable over any program. Leave it out (or make it dark) for a white logo.");
  L.at(2, 8);
  const logo = shape(L, [parts, "trigger 1"], RECT, { width: 1, height: 0.22, "pivot x": "right", "pivot y": "top" }, [1, 1, 1], { posX: 1.85, posY: 1.0 });
  L.link(tex, "Texture", logo.m, "texture").link(w, "result", logo.mesh, "width").link(scale, "result", logo.t, "scale").link(out, "value", logo.m, "a");
  L.at(3, 8).note("Logo", "Top right, pivot right / top so it scales from the corner; width = height x the image's aspect, so any logo fits.");
  return L;
}

// ---- 6 GPU, not CPU --------------------------------------------------------------------------------------------

/** the dot field all three versions draw: "count" dots at random places, the field slowly turning */
function field(L: Lesson, title: string, text: string) {
  const seq = start(L, { clear: [0, 0, 0] });
  L.at(1, 0).note(title, text);
  L.at(0, 4);
  const count = L.number("count", 2000);
  L.at(1, 4).note("count", "SEL control: how many dots. Raise it in the switcher and watch the cost on this patch's button (CPU ms, GPU ms per frame).");
  L.at(0, 7);
  const timer = L.op("Ops.Anim.Timer_v2");
  const turn = L.op("Ops.Math.Multiply", { number2: 3 });
  L.link(timer, "Time", turn, "number1");
  return { seq, count, timer, turn };
}

const DOT = { radius: 0.012, segments: 12 };
const DOT_RGB = [1, 0.85, 0.6];

/** "count" random positions (x, y, z per dot) in an array: computed once, again only when count changes */
function positions(L: Lesson, count: string): string {
  const pos = L.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 2000, Mode: "ABC", "Random Seed ": 7, "Min A": -2.2, "Max A": 2.2, "Min B": -1.2, "Max B": 1.2, "Min C": 0, "Max C": 0 });
  L.link(count, "Value", pos, "Num Values");
  return pos;
}

function manyCpu(): Lesson {
  const L = new Lesson();
  const { seq, count, turn } = field(L, "13a · Many things, the CPU way", `
    The same dot field three times (13a, 13b, 13c); compare their cost on the patch buttons.
    Here: Repeat_v2 runs its Next "count" times a frame. Each run reads the dot's x and y from the array, sets a Transform and draws a circle:
    for 2000 dots that is 2000 x 5 op evaluations on the CPU and 2000 draw calls, every frame. The GPU is idle most of the time, waiting.
    Repeat is fine for 5 or 50 things; for hundreds use instancing (13b) or a shader (13c).`);
  L.at(0, 10);
  const pos = positions(L, count);
  const turning = L.op("Ops.Graphics.Transform");
  const mat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: DOT_RGB[0], g: DOT_RGB[1], b: DOT_RGB[2], a: 1 });
  L.link(seq, "trigger 0", turning, "render").link(turning, "trigger", mat, "render").link(turn, "result", turning, "rotZ");
  L.at(2, 4);
  const rep = L.op("Ops.Trigger.Repeat_v2", { Repeats: 2000 });
  L.link(mat, "trigger", rep, "Execute").link(count, "Value", rep, "Repeats");
  const ix = L.op("Ops.Math.Multiply", { number2: 3 });
  const iy = L.op("Ops.Math.Sum", { number2: 1 });
  const gx = L.op("Ops.Array.ArrayGetNumber");
  const gy = L.op("Ops.Array.ArrayGetNumber");
  L.link(rep, "index", ix, "number1").link(ix, "result", iy, "number1");
  L.link(pos, "Array Out", gx, "array").link(ix, "result", gx, "index").link(pos, "Array Out", gy, "array").link(iy, "result", gy, "index");
  const t = L.op("Ops.Graphics.Transform");
  const dot = L.op(CIRCLE, DOT);
  L.link(rep, "Next", t, "render").link(t, "trigger", dot, "render").link(gx, "value", t, "posX").link(gy, "value", t, "posY");
  L.at(3, 4).note("Per dot, per frame", "index -> x = array[3 i], y = array[3 i + 1] -> Transform -> Circle. Everything below Repeat runs count times a frame.");
  return L;
}

function manyInstanced(): Lesson {
  const L = new Lesson();
  const { seq, count, turn } = field(L, "13b · Many things, instanced", `
    The same field with MeshInstancer_v4: the positions array goes to the GPU, the circle's geometry once, and ONE draw call draws every copy.
    The CPU does the same work for 20 dots as for 20000. The array is computed once and again only when "count" changes;
    keep it that way: an array op that changes every frame loops over all its values on the CPU and uploads them again.
    Moving the whole field (the Transform above) is free. Moving every dot differently: do it in a shader (13c), or with a shader effect on the instancer.`);
  L.at(0, 10);
  const pos = positions(L, count);
  const all = shape(L, [seq, "trigger 0"], CIRCLE, { ...DOT, Draw: false }, DOT_RGB);
  L.link(turn, "result", all.t, "rotZ");
  L.at(2, 10);
  const inst = L.op("Ops.Gl.MeshInstancer_v4");
  L.link(all.mesh, "trigger", inst, "exe").link(all.mesh, "geometry", inst, "geom").link(pos, "Array Out", inst, "positions");
  L.at(3, 10).note("One draw call", "Circle with Draw off only provides its geometry; MeshInstancer_v4 draws it at every position of the array.");
  return L;
}

const FIELD_FRAG = `IN vec2 texCoord;
UNI float count; // range 100 100000
UNI float twinkle; // range 0 1
UNI vec3 dotColor; // color
UNI float time; // hidden
UNI float aspect; // hidden

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

void main()
{
    // this pixel in scene units (y from -1.125 to 1.125), turned back by the field's angle (3 degrees a second)
    vec2 p = (texCoord - 0.5) * vec2(aspect, 1.0) * 2.25;
    float a = -radians(time * 3.0);
    p = mat2(cos(a), sin(a), -sin(a), cos(a)) * p;
    // one dot per grid cell, at a random place in it: count dots over the 4.4 x 2.4 the other versions fill
    float perUnit = sqrt(count / (4.4 * 2.4));
    vec2 cell = floor(p * perUnit);
    vec2 centre = (cell + 0.2 + 0.6 * vec2(hash(cell), hash(cell + 17.0))) / perUnit;
    float d = length(p - centre);
    float aa = fwidth(p.y); // one pixel in scene units (fwidth(d) would jump at the cell borders)
    float on = 1.0 - smoothstep(0.012 - aa, 0.012 + aa, d);
    // every dot its own twinkle: per-dot animation costs nothing extra here
    on *= 1.0 - twinkle * 0.5 * (1.0 + sin(time * 3.0 + hash(cell + 5.0) * 6.2832));
    outColor = vec4(dotColor * on, 1.0);
}`;

function manyShader(): Lesson {
  const L = new Lesson();
  const { seq, count, timer } = field(L, "13c · Many things, in a shader", `
    No dots at all: one rectangle over the frame, and a fragment shader that asks for every pixel "am I inside a dot?".
    The cost depends on the pixels, not on the number of dots: 100 or 100 000 cost the same. The CPU does nothing but set 5 uniforms.
    And every dot can do its own thing for free: here each twinkles at its own phase ("twinkle", an SEL control), which 13a would pay for per dot on the CPU.
    The positions come from a hash of the grid cell instead of an array: shaders compute, they do not look things up in long lists.`);
  L.at(2, 4);
  const info = L.op("Ops.Gl.CanvasInfo");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": FIELD_FRAG, count: 2000, twinkle: 0.5, "dotColor X": DOT_RGB[0], "dotColor Y": DOT_RGB[1], "dotColor Z": DOT_RGB[2] });
  const full = L.op(FULL);
  L.link(seq, "trigger 0", sh, "render").link(sh, "trigger", full, "render");
  L.link(count, "Value", sh, "count").link(timer, "Time", sh, "time").link(info, "Aspect Ratio", sh, "aspect");
  L.at(3, 4).note("The shader", "Open Fragment Code: a grid of cells, a random point per cell (a hash), the distance to it = inside the dot or not. fwidth(p.y) = one pixel: the edge is smoothed over it.");
  return L;
}

// ---- the show --------------------------------------------------------------------------------------------------

const CHAPTERS: [string, string, [string, () => Lesson][], boolean?][] = [
  ["1 Basics", "1-basics", [["01-first-shape", firstShape], ["02-time", time], ["03-texture-layers", textureStack]]],
  ["2 Slow & fast", "2-dynamics", [["04-slow-background", slowBackground], ["05-fast-hits", fastHits]]],
  ["3 Audio", "3-audio", [["06-audio-level", audioLevel], ["07-bass-and-beat", bassAndBeat], ["08-spectrum-shader", spectrumShader]]],
  ["4 Rooms & walls", "4-rooms", [["09-dark-room", darkRoom], ["10-led-wall", ledWall]]],
  ["5 Keys", "5-keys", [["11-lt-lower-third", lowerThird], ["12-key-logo-bug", logoBug]], true],
  ["6 GPU, not CPU", "6-gpu", [["13a-many-cpu", manyCpu], ["13b-many-instanced", manyInstanced], ["13c-many-shader", manyShader]]],
];

const show = {
  fps: 50,
  clock: "STAGE",
  groups: CHAPTERS.map(([name, folder, , restart]) => (restart ? { name, folder, restart: true } : { name, folder })),
  mes: [
    { name: "STAGE", width: 1920, height: 1080, keys: 2 },
    { name: "LED", width: 768, height: 256 },
  ],
};

const layout = existsSync(join(out, "layout.json")) ? readFileSync(join(out, "layout.json")) : null;
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
writeFileSync(join(out, "show.json"), JSON.stringify(show, null, 2) + "\n");
let n = 0;
for (const [, folder, lessons] of CHAPTERS) {
  for (const [name, make] of lessons) {
    const L = make();
    const dir = join(out, folder, name);
    mkdirSync(dir, { recursive: true });
    for (const [from, to] of L.files) copyFileSync(from, join(dir, to));
    writeFileSync(join(dir, "patch.json"), JSON.stringify(L.json(), null, 1) + "\n");
    n++;
  }
}
if (layout) writeFileSync(join(out, "layout.json"), layout);
console.log(`wrote ${n} lessons in ${CHAPTERS.length} chapters to ${out}`);
