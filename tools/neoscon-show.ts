// Writes shows/neoscon/: the NeosCon LED wall scenes of the openrndr show (openrndr-neosconviz), one cables patch
// per scene, for `cables-native live --folder shows/neoscon` (and the editor). Run once to (re)generate; after that
// the patches are edited in the cables editor, not here.
//   node tools/neoscon-show.ts [<openrndr-neosconviz dir>] [<out dir>]
//
// Every scene is MainLoop -> CustomShader_v2 -> FullscreenRectangle_v2 (no texture: it draws with the custom
// shader), Timer_v2 feeding time (seconds), CanvasInfo the resolution. What the openrndr show changed live is a uniform, so a port on the
// shader op: bpm (time runs in beats, like openrndr's BeatClock phase), and for the tixy scenes color1, color2 and
// param1 (the "CUSTOM Value" fader).
//
// - tixy: the formulas of Main.kt shaderScript(), written for GLSL ES 3 (explicit int -> float). x and y are pixels
//   on a wall 256 px high (the LED wall is 3 panels of 256x256), so a formula looks the same at any output size.
// - Shadertoy: the projects in flow/shadertoy/projects that need no input channel (the audio ones read the
//   microphone as a texture: AnalyzerTexture is not ported yet). Their code is used unchanged: mainImage becomes
//   main, fragCoord / fragColor / iResolution / iTime are defines over the cables shader's inputs.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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

function patch(frag: string, values: Uniforms): unknown {
  const p = new PatchBuilder();
  const loop = p.op("Ops.Gl.MainLoop");
  const canvas = p.op("Ops.Gl.CanvasInfo");
  const shader = p.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": frag, ...values });
  const rect = p.op("Ops.Gl.Meshes.FullscreenRectangle_v2");
  p.link(loop, "trigger", shader, "render").link(shader, "trigger", rect, "render");
  const timer = p.op("Ops.Anim.Timer_v2");
  p.link(timer, "Time", shader, "time");
  p.link(canvas, "width", shader, "resX").link(canvas, "height", shader, "resY");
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
{{MODULES_HEAD}}

#define PI 3.14159265

// > 0: color1 scaled by the value (full from 1), < 0: color2 scaled by -value
vec3 tixy(float v)
{
    if (v >= 0.0) return color1 * min(v, 1.0);
    return color2 * min(-v, 1.0);
}

void main()
{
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
  ["sierpinski", "col = ((4 * tInt & iInt / 4 & xInt / 4 & yInt / 4) > 0) ? color1 : color2;"],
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

// openrndr's TixyVars defaults: RED / BLACK, CUSTOM Value 1
const TIXY_VALUES: Uniforms = { bpm: BPM, param1: 1, "color1 X": 1, "color1 Y": 0, "color1 Z": 0, "color2 X": 0, "color2 Y": 0, "color2 Z": 0 };

// ---- Shadertoy -------------------------------------------------------------------------------------------------

const SHADERTOY: [string, string][] = [
  ["shader-intro", "shaderIntro"],
  ["retro-sun", "retroSun"],
  ["fractal-wave", "fractalWave"],
  ["one-of-thousands", "oneOfThousands"],
  ["plezier-glass", "plezierGlass"],
];

function shadertoyFrag(dir: string): string {
  let code = readFileSync(join(projects, dir, "image.glsl"), "utf8");
  if (/iChannel\d/.test(code)) throw new Error(`${dir} reads an input channel`);
  const sig = /void\s+mainImage\s*\(\s*out\s+vec4\s+fragColor\s*,\s*in\s+vec2\s+fragCoord\s*\)/;
  if (!sig.test(code)) throw new Error(`${dir}: no mainImage`);
  code = code.replace(sig, "void main()").replace(/^\s*precision\s+\w+\s+float\s*;\s*$/m, "");
  return `IN vec2 texCoord;
UNI float resX;
UNI float resY;
UNI float time;
UNI float bpm;
{{MODULES_HEAD}}

// Shadertoy's inputs; time in beats at 60 bpm is Shadertoy's own speed
#define iResolution vec3(resX, resY, 1.0)
#define fragCoord (texCoord * vec2(resX, resY))
#define fragColor outColor
#define iTime (time * bpm / 60.0)

${code.trim()}
`;
}

// ---- write -----------------------------------------------------------------------------------------------------

const scenes: [string, string, Uniforms][] = [
  ...TIXY.map(([name, f]): [string, string, Uniforms] => [`tixy-${name}`, tixyFrag(f), TIXY_VALUES]),
  ...SHADERTOY.map(([name, dir]): [string, string, Uniforms] => [name, shadertoyFrag(dir), { bpm: BPM }]),
];

rmSync(out, { recursive: true, force: true });
scenes.forEach(([name, frag, values], i) => {
  const dir = join(out, `${String(i + 1).padStart(2, "0")}-${name}`);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "patch.json"), JSON.stringify(patch(frag, values), null, 1) + "\n");
});
console.log(`wrote ${scenes.length} scenes to ${out}`);
