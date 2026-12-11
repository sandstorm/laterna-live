// Writes shows/neoscon/: the NeosCon LED wall scenes of the openrndr show (openrndr-neosconviz), one cables patch
// per scene, for `cables-native live --folder shows/neoscon` (and the editor). Run once to (re)generate; after that
// the patches are edited in the cables editor, not here.
//   node tools/neoscon-show.ts [<openrndr-neosconviz dir>] [<out dir>]
//
// Every scene: MainLoop -> Sequence
//   0: (scenes that listen) AudioInput_v3 -> AudioAnalyzer_v2 -> ArrayToTexture_v2: Shadertoy's microphone texture
//   1: RenderToTexture_v3 -> CustomShader_v2 (the scene) -> FullscreenRectangle_v2
//   2: CustomShader_v2 "post" (the texture, kaleidoscope + mirror) -> FullscreenRectangle_v2
// Timer_v2 gives the time (seconds), CanvasInfo the resolution. What the openrndr show changed live is a port on a
// shader op: bpm (time runs in beats, like openrndr's BeatClock phase); for the tixy scenes color1, color2, param1
// (the "CUSTOM Value" fader) and the audio sensitivities; on "post" segments (kaleidoscope, 0 = off) and mirror.
//
// - tixy: the formulas of Main.kt shaderScript(), written for GLSL ES 3 (explicit int -> float). x and y are pixels
//   on a wall 256 px high (the LED wall is 3 panels of 256x256), so a formula looks the same at any output size.
//   shade1 (openrndr: the level of FFT band 2) is the level of the spectrum around 100 Hz; shade2 (openrndr: 1 on a
//   beat onset, else 0.2) is 1 while that level jumps above its smoothed value (Ops.Anim.Smooth) by "threshold".
//   Each scales its colour by (1 - sensitivity) + sensitivity * shade, as TixyVars does.
// - Shadertoy: the projects in flow/shadertoy/projects with one image pass. Their code is used as it is (plus the
//   few fixes GLSL ES needs where openrndr's desktop GLSL converted int to float): mainImage becomes main,
//   fragCoord / fragColor / iResolution / iTime are defines over the cables shader's inputs. The microphone ones
//   get Shadertoy's audio texture as iChannel0: 512 x 2, row 0 the spectrum, row 1 the waveform (WebAudio analyser
//   bytes, fftSize 1024, like Shadertoy). "new max" of the two MapRangeArrays is the gain.
// - post: openrndr's MirrorShader (the middle of 3 panels on all three) and KaleidoscopeShader (segments around the
//   centre of a square panel; on the wall every panel shows the middle panel's kaleidoscope).
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { PatchBuilder } from "../conformance/lib/patch.ts";

const root = new URL("..", import.meta.url).pathname;
const src = process.argv[2] || join(homedir(), "src/konzepte/openrndr-neosconviz");
const out = process.argv[3] || join(root, "shows/neoscon");
const projects = join(src, "src/main/kotlin/flow/shadertoy/projects");

/** openrndr's default (FlowProgram initialBpm) */
const BPM = 88;

type Uniforms = Record<string, number | boolean>;
type Kind = "plain" | "audio" | "tixy";

const POST = `IN vec2 texCoord;
UNI sampler2D tex;
UNI float resX;
UNI float resY;
UNI float segments;
UNI bool mirror;
{{MODULES_HEAD}}

void main()
{
    vec2 uv = texCoord;
    // mirror: every third of the width shows the middle one
    if (mirror) uv.x = mod(uv.x, 1.0 / 3.0) + 1.0 / 3.0;
    if (segments > 0.01)
    {
        // square panels (as wide as the output is high), each the kaleidoscope of the middle panel
        float pw = min(resY / resX, 1.0);
        vec2 s = vec2(mod(texCoord.x, pw) / pw, texCoord.y) - 0.5;
        float r = length(s);
        float a = atan(s.y, s.x);
        float seg = 6.28318530718 / segments;
        a -= seg * floor(a / seg);
        a = min(a, seg - a);
        vec2 k = vec2(cos(a), sin(a)) * r + 0.5;
        k = max(min(k, 2.0 - k), -k);
        uv = vec2(0.5 + (k.x - 0.5) * pw, k.y);
    }
    vec4 col = texture(tex, uv);
    {{MODULE_COLOR}}
    outColor = col;
}
`;

function patch(frag: string, values: Uniforms, kind: Kind): unknown {
  const p = new PatchBuilder();
  const loop = p.op("Ops.Gl.MainLoop");
  const seq = p.op("Ops.Trigger.Sequence");
  const canvas = p.op("Ops.Gl.CanvasInfo");
  const timer = p.op("Ops.Anim.Timer_v2");
  p.link(loop, "trigger", seq, "exe");

  const rtt = p.op("Ops.Gl.RenderToTexture_v3", { Depth: false });
  const shader = p.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": frag, ...values });
  const rect = p.op("Ops.Gl.Meshes.FullscreenRectangle_v2");
  p.link(seq, "trigger 1", rtt, "render").link(rtt, "trigger", shader, "render").link(shader, "trigger", rect, "render");
  p.link(timer, "Time", shader, "time").link(canvas, "width", shader, "resX").link(canvas, "height", shader, "resY");

  const post = p.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": POST, segments: 0, mirror: false });
  const rect2 = p.op("Ops.Gl.Meshes.FullscreenRectangle_v2");
  p.link(seq, "trigger 2", post, "render").link(post, "trigger", rect2, "render");
  p.link(rtt, "texture", post, "tex").link(canvas, "width", post, "resX").link(canvas, "height", post, "resY");

  if (kind !== "plain") {
    const input = p.op("Ops.WebAudio.AudioInput_v3");
    const an = p.op("Ops.WebAudio.AudioAnalyzer_v2", { "FFT size": 1024, Smoothing: 0.8, Min: -100, Max: -30 });
    const fft = p.op("Ops.Array.MapRangeArray", { "old min": 0, "old max": 255, "new min": 0, "new max": 1 });
    const wave = p.op("Ops.Array.MapRangeArray", { "old min": 0, "old max": 255, "new min": 0, "new max": 1 });
    const merge = p.op("Ops.Array.ArrayMerge_v3");
    const tex = p.op("Ops.Gl.ArrayToTexture_v2", { "Source Structure": "MONO", width: 512, height: 2, "Pixel Format": "RGBA 8bit ubyte", Filter: "linear", Wrap: "clamp to edge" });
    p.link(input, "Audio Out", an, "Audio In").link(an, "FFT Array", fft, "array").link(an, "Waveform Array", wave, "array");
    p.link(fft, "result", merge, "Array 0").link(wave, "result", merge, "Array 1").link(merge, "Result", tex, "array");
    p.link(tex, "Texture out", shader, "iChannel0");
    p.link(seq, "trigger 0", an, "Trigger In");
    if (kind === "tixy") {
      // beat: the level of bin 2 (~100 Hz, bytes) above its smoothed value by "threshold"
      const level = p.op("Ops.Array.ArrayGetNumber", { index: 2 });
      const smooth = p.op("Ops.Anim.Smooth", { "Separate inc/dec": false, "Inc factor": 8, "Dec factor": 8 });
      const diff = p.op("Ops.Math.Subtract");
      const onset = p.op("Ops.Math.Compare.GreaterThan", { number2: 12 });
      p.link(an, "FFT Array", level, "array").link(level, "value", smooth, "Value").link(level, "value", diff, "number1");
      p.link(smooth, "Result", diff, "number2").link(diff, "result", onset, "number1").link(onset, "result", shader, "beat");
      p.link(an, "Trigger Out", smooth, "Update").link(smooth, "Next", tex, "Update");
    } else {
      p.link(an, "Trigger Out", tex, "Update");
    }
  }
  return p.json();
}

// ---- tixy ----------------------------------------------------------------------------------------------------

const TIXY_HEAD = `IN vec2 texCoord;
UNI float resX;
UNI float resY;
UNI float time;
UNI float bpm;
UNI float param1;
UNI vec3 color1;
UNI vec3 color2;
UNI sampler2D iChannel0;
UNI float beat;
UNI float shade1Sensitivity;
UNI float shade2Sensitivity;
{{MODULES_HEAD}}

#define PI 3.14159265

vec3 c1;
vec3 c2;

// > 0: color1 scaled by the value (full from 1), < 0: color2 scaled by -value
vec3 tixy(float v)
{
    if (v >= 0.0) return c1 * min(v, 1.0);
    return c2 * min(-v, 1.0);
}

void main()
{
    // the sound: shade1 the level around 100 Hz, shade2 1 on a beat, else 0.2
    float shade1 = clamp((texture(iChannel0, vec2(2.5 / 512.0, 0.25)).r - 0.3) / 0.6, 0.0, 1.0);
    float shade2 = beat > 0.5 ? 1.0 : 0.2;
    c1 = color1 * ((1.0 - shade1Sensitivity) + shade1Sensitivity * shade1);
    c2 = color2 * ((1.0 - shade2Sensitivity) + shade2Sensitivity * shade2);

    // pixels of a wall 256 px high, (0,0) bottom left; t in beats
    float x = floor(texCoord.x * resX * 256.0 / resY);
    float y = floor(texCoord.y * 256.0);
    float t = time * bpm / 60.0;
    float i = y * 256.0 + x;
    int xInt = int(x);
    int yInt = int(y);
    int iInt = int(i);
    int tInt = int(t);
    vec3 col;
`;

/** [folder name, formula or statements setting col] */
const TIXY: [string, string][] = [
  ["test-circles", "sin((y - t * param1 * 128.0) / 256.0 * float(xInt / 100)) + cos(t * PI)"],
  ["random", "cos(t * PI / 2.0 + float(xInt / 5) * 256.0 / 5.0 + float(xInt / 5) + float(xInt / 5) * 30.0 * float(yInt / 5) * param1)"],
  ["wave-bottom-top", "sin(y / 128.0 + t * PI)"],
  ["sine-pulsating", "sin(t * PI) * (sin(x / 100.0) - y / 100.0)"],
  ["sine-pulsating-tan", "sin(x / 10.0 - t) * (tan(x / 100.0 - t) - y / 100.0)"],
  ["sine-pulsating-block", "sin(t * PI) * (sin(float(xInt / 20)) - y / 100.0)"],
  ["sine-pulsating-block-2", "0.5 + 2.0 * sin((float(xInt / 100) - 0.3) * (t * PI) / 10.0) * (sin(float(xInt / 20)) - y / 100.0)"],
  ["sierpinski", "col = ((4 * tInt & iInt / 4 & xInt / 4 & yInt / 4) > 0) ? c1 : c2;"],
  ["organic-blob", "sin(x / 15.0 + sin(y / 10.0 + t)) * cos(y / 20.0 + cos(x / 15.0 + t * 0.7))"],
  ["turbulence", "sin(x * 0.1 + sin(y * 0.07 + t * 2.0)) + cos(y * 0.08 + cos(x * 0.09 + t * 1.3)) - cos(t * 0.5)"],
  ["ripples", "sin(x / 10.0 + 2.0 * sin(y / 15.0 + t)) + cos(y / 12.0 + 1.5 * cos(x / 18.0 + t * 1.3)) + 0.5 * sin(t * 3.0)"],
];

function tixyFrag(formula: string): string {
  const body = formula.startsWith("col =") ? formula : `col = tixy(${formula});`;
  return `${TIXY_HEAD}    ${body}
    {{MODULE_COLOR}}
    outColor = vec4(col, 1.0);
}
`;
}

// openrndr's TixyVars defaults: RED / BLACK, CUSTOM Value 1, sensitivities 0.1
const TIXY_VALUES: Uniforms = {
  bpm: BPM, param1: 1, "color1 X": 1, "color1 Y": 0, "color1 Z": 0, "color2 X": 0, "color2 Y": 0, "color2 Z": 0,
  shade1Sensitivity: 0.1, shade2Sensitivity: 0.1,
};

// ---- Shadertoy -------------------------------------------------------------------------------------------------

/** [folder name, project dir, GLSL ES fixes ([desktop GLSL, ES] replacements)] */
type Toy = [string, string, [string, string][]?];

const SHADERTOY: Toy[] = [
  ["shader-intro", "shaderIntro"],
  ["retro-sun", "retroSun"],
  ["fractal-wave", "fractalWave"],
  ["one-of-thousands", "oneOfThousands"],
  ["plezier-glass", "plezierGlass"],
];

/** the microphone scenes */
const SHADERTOY_AUDIO: Toy[] = [
  ["audio-spectrogram", "spectrogram"],
  ["audio-waves", "wavesRemix", [["texture(iChannel0, vec2(frequency / 512.0, 0)).x / 10;", "texture(iChannel0, vec2(frequency / 512.0, 0)).x / 10.0;"]]],
  ["audio-jj2", "jj2"],
  ["audio-sound-cand", "soundCand"],
  ["audio-sound-clipse", "soundClipse"],
  ["audio-soundshader-x", "soundshaderX"],
  ["audio-jasz-universe", "jaszUniverse"],
  ["audio-input-test", "soundInputTest"],
];

function shadertoyFrag(dir: string, fixes: [string, string][] = [], audio = false): string {
  let code = readFileSync(join(projects, dir, "image.glsl"), "utf8");
  for (const [a, b] of fixes) {
    if (!code.includes(a)) throw new Error(`${dir}: fix does not apply: ${a}`);
    code = code.split(a).join(b);
  }
  if (!audio && /iChannel\d/.test(code)) throw new Error(`${dir} reads an input channel`);
  const common = join(projects, dir, "common.glsl");
  if (existsSync(common)) code = readFileSync(common, "utf8").trim() + "\n\n" + code;
  const sig = /void\s+mainImage\s*\(\s*out\s+vec4\s+fragColor\s*,\s*in\s+vec2\s+fragCoord\s*\)/;
  if (!sig.test(code)) throw new Error(`${dir}: no mainImage`);
  code = code.replace(sig, "void main()").replace(/^\s*precision\s+\w+\s+float\s*;\s*$/m, "");
  return `IN vec2 texCoord;
UNI float resX;
UNI float resY;
UNI float time;
UNI float bpm;
${audio ? "UNI sampler2D iChannel0;\n" : ""}{{MODULES_HEAD}}

// Shadertoy's inputs; time in beats (at 60 bpm Shadertoy's own speed)
#define iResolution vec3(resX, resY, 1.0)
#define fragCoord (texCoord * vec2(resX, resY))
#define fragColor outColor
#define iTime (time * bpm / 60.0)
// no mouse on the wall (openrndr: 0 until dragged)
#define iMouse vec4(0.0)

${code.trim()}
`;
}

// ---- write -----------------------------------------------------------------------------------------------------

type Scene = [string, string, Uniforms, Kind];
const scenes: Scene[] = [
  ...TIXY.map(([name, f]): Scene => [`tixy-${name}`, tixyFrag(f), TIXY_VALUES, "tixy"]),
  ...SHADERTOY.map(([name, dir, fixes]): Scene => [name, shadertoyFrag(dir, fixes), { bpm: BPM }, "plain"]),
  ...SHADERTOY_AUDIO.map(([name, dir, fixes]): Scene => [name, shadertoyFrag(dir, fixes, true), { bpm: BPM }, "audio"]),
];

rmSync(out, { recursive: true, force: true });
scenes.forEach(([name, frag, values, kind], i) => {
  const dir = join(out, `${String(i + 1).padStart(2, "0")}-${name}`);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "patch.json"), JSON.stringify(patch(frag, values, kind), null, 1) + "\n");
});
console.log(`wrote ${scenes.length} scenes to ${out}`);
