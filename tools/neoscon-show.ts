// Writes the groups led-* and keys-logos of shows/showcase/: the NeosCon LED wall scenes of the openrndr show (openrndr-neosconviz), one cables patch
// per scene, for `laterna shows/showcase` (and the editor).
//   node tools/neoscon-show.ts [<name filters, comma separated> | all] [<openrndr-neosconviz dir>] [<out dir>]
// The tixy scenes (tixy) need nothing from openrndr-neosconviz, the others their shaders and images.
//
// Every scene: MainLoop -> Sequence
//   0: (scenes that listen) AudioInput_v3 -> AudioAnalyzer_v2 -> ArrayToTexture_v2: Shadertoy's microphone texture
//   1: RenderToTexture_v3 -> CustomShader_v2 (the scene) -> FullscreenRectangle_v2
//   2: CustomShader_v2 "post" (the texture, kaleidoscope + mirror) -> FullscreenRectangle_v2
// Timer_v2 gives the time (seconds), CanvasInfo the resolution. What the openrndr show changed live is a port on a
// shader op: bpm (time runs in beats, like openrndr's BeatClock phase); for the tixy scenes colA, colB, param1
// (the "CUSTOM Value" fader) and the audio sensitivities; on "post" segments (kaleidoscope, 0 = off) and mirror.
//
// - tixy: tools/tixy-scenes.ts (after the formulas of Main.kt shaderScript()). shade1 is the level of the spectrum around
//   100 Hz; "beat" jumps to 1 when that level is above its smoothed value (Ops.Anim.Smooth) by "number2", and falls
//   back to 0 in about a third of a second (a second Smooth).
// - Shadertoy: the projects in flow/shadertoy/projects with one image pass. Their code is used as it is (plus the
//   few fixes GLSL ES needs where openrndr's desktop GLSL converted int to float): mainImage becomes main,
//   fragCoord / fragColor / iResolution / iTime are defines over the cables shader's inputs. The microphone ones
//   get Shadertoy's audio texture as iChannel0: 512 x 2, row 0 the spectrum, row 1 the waveform (WebAudio analyser
//   bytes, fftSize 1024, like Shadertoy). "new max" of the two MapRangeArrays is the gain.
// - keys (for the switcher's downstream keys): the logo and text layers, each an image drawn per square panel by a
//   shader (size, position in the panel, which panel: 0 = all, opacity) on a transparent MainLoop_v2, so the
//   switcher keys it by its alpha. Images and the font come from the openrndr repo (copied next to the patch).
// - key-smoke: openrndr's smoke layer, the fluid simulation "Chimera's Breath" (Shadertoy 4tGfDW, flow/shadertoy/
//   projects/fluidSim): buffers A, B, C, D each a RenderToTexture_v3 (16 bit float, blending off) with the buffer's
//   shader, D's own last frame kept by CopyTexture_v3; the image pass draws D with its brightness as the key.
//   The passes use gl_FragCoord as fragCoord, so what they write and read lines up with the textures.
// - post: openrndr's MirrorShader (the middle of 3 panels on all three) and KaleidoscopeShader (segments around the
//   centre of a square panel; on the wall every panel shows the middle panel's kaleidoscope).
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { PatchBuilder } from "../conformance/lib/patch.ts";
import { TIXY, tixyFrag, tixyValues } from "./tixy-scenes.ts";

const root = new URL("..", import.meta.url).pathname;
/** only scenes whose name contains one of these; null: all */
const only = process.argv[2] && process.argv[2] !== "all" ? process.argv[2].split(",") : null;
const src = process.argv[3] || join(homedir(), "src/konzepte/openrndr-neosconviz");
const out = process.argv[4] || join(root, "shows/showcase");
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
      p.link(smooth, "Result", diff, "number2").link(diff, "result", onset, "number1");
      // up at once, down in about a third of a second
      const hit = p.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 1, "Dec factor": 8 });
      p.link(onset, "result", hit, "Value").link(hit, "Result", shader, "beat");
      p.link(an, "Trigger Out", smooth, "Update").link(smooth, "Next", hit, "Update").link(hit, "Next", tex, "Update");
    } else {
      p.link(an, "Trigger Out", tex, "Update");
    }
  }
  return p.json();
}

// ---- Shadertoy -------------------------------------------------------------------------------------------------

/** [number and folder name, project dir, GLSL ES fixes ([desktop GLSL, ES] replacements)] */
type Toy = [number, string, string, [string, string][]?];

const SHADERTOY: Toy[] = [
  [12, "shader-intro", "shaderIntro"],
  [13, "retro-sun", "retroSun"],
  [16, "plezier-glass", "plezierGlass"],
];

/** the microphone scenes */
const SHADERTOY_AUDIO: Toy[] = [
  [17, "audio-spectrogram", "spectrogram"],
  [18, "audio-waves", "wavesRemix", [["texture(iChannel0, vec2(frequency / 512.0, 0)).x / 10;", "texture(iChannel0, vec2(frequency / 512.0, 0)).x / 10.0;"]]],
  [19, "audio-jj2", "jj2"],
  [20, "audio-sound-cand", "soundCand"],
  [21, "audio-sound-clipse", "soundClipse"],
  [22, "audio-soundshader-x", "soundshaderX"],
  [23, "audio-jasz-universe", "jaszUniverse"],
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
UNI float bpm; // range 0 200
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

// ---- keys ------------------------------------------------------------------------------------------------------

const PANEL_IMAGE = `IN vec2 texCoord;
UNI sampler2D tex;
UNI float resX;
UNI float resY;
UNI float texW;
UNI float texH;
UNI float size;
UNI float posX;
UNI float posY;
UNI float panel;
UNI float opacity;
UNI float lumaKey;
{{MODULES_HEAD}}

// the image in a box of \`size\` (of the panel height) at (posX, posY) of a square panel (as wide as the output is high);
// panel 0: on every panel, 1, 2, 3: on that one only; transparent around it
void main()
{
    float pw = resY;
    float px = texCoord.x * resX;
    float idx = floor(px / pw);
    vec4 col = vec4(0.0);
    if (panel < 0.5 || abs(idx - (panel - 1.0)) < 0.5)
    {
        // y up (FullscreenRectangle's texCoord runs top-down; the scenes are turned back by their post pass)
        vec2 local = vec2(px - idx * pw, (1.0 - texCoord.y) * resY) / pw;
        float aspect = texW / max(texH, 1e-6);
        vec2 box = aspect >= 1.0 ? vec2(size, size / aspect) : vec2(size * aspect, size);
        vec2 uv = (local - vec2(posX, posY)) / box + 0.5;
        if (all(greaterThanEqual(uv, vec2(0.0))) && all(lessThanEqual(uv, vec2(1.0)))) col = texture(tex, uv);
    }
    // an opaque image (video) keyed by its brightness
    if (lumaKey > 0.5) { float l = max(col.r, max(col.g, col.b)); col = vec4(l > 0.0 ? col.rgb / l : col.rgb, l * col.a); }
    col.a *= opacity;
    {{MODULE_COLOR}}
    outColor = col;
}
`;

/** [number and folder name, files to copy (openrndr name -> patch folder name), patch] */
type Key = [number, string, [string, string][], () => unknown];

/** image: makes the texture source, returns the op (and its trigger port, default "Render") to run first each frame */
function keyPatch(image: (p: PatchBuilder, shader: string) => string | [string, string] | null, values: Uniforms): unknown {
  const p = new PatchBuilder();
  const loop = p.op("Ops.Gl.MainLoop_v2", { Transparent: true });
  const seq = p.op("Ops.Trigger.Sequence");
  const canvas = p.op("Ops.Gl.CanvasInfo");
  const shader = p.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": PANEL_IMAGE, texW: 1, texH: 1, panel: 0, opacity: 1, ...values });
  const rect = p.op("Ops.Gl.Meshes.FullscreenRectangle_v2");
  p.link(loop, "trigger", seq, "exe").link(seq, "trigger 1", shader, "render").link(shader, "trigger", rect, "render");
  p.link(canvas, "width", shader, "resX").link(canvas, "height", shader, "resY");
  const pre = image(p, shader);
  if (pre) {
    const [op, port] = typeof pre === "string" ? [pre, "Render"] : pre;
    p.link(seq, "trigger 0", op, port);
  }
  return p.json();
}

function logo(file: string, size: number): () => unknown {
  return () => keyPatch((p, shader) => {
    const t = p.op("Ops.Gl.Texture_v3", { File: file, Filter: "mipmap", Wrap: "clamp to edge" });
    p.link(t, "Texture", shader, "tex").link(t, "Width", shader, "texW").link(t, "Height", shader, "texH");
    return null;
  }, { size, posX: 0.5, posY: 0.5 });
}

const FLUID = join(projects, "fluidSim");
/** GLSL ES fixes of the fluid simulation (openrndr's desktop GLSL converted int to float) */
const FLUID_FIXES: [string, string][] = [
  ["float forceFac = 1 - pow((1 - sdf), 3.0);", "float forceFac = 1.0 - pow((1.0 - sdf), 3.0);"],
  ["float colFac = sdf * (1 - blend) + blend;", "float colFac = sdf * (1.0 - blend) + blend;"],
];

function fluidFrag(tab: string, channels: number, image = false): string {
  let code = readFileSync(join(FLUID, "common.glsl"), "utf8").trim() + "\n\n" + readFileSync(join(FLUID, tab + ".glsl"), "utf8").trim();
  for (const [a, b] of FLUID_FIXES) code = code.split(a).join(b);
  code = code.replace(/void\s+mainImage\s*\(\s*out\s+vec4\s+fragColor\s*,\s*in\s+vec2\s+fragCoord\s*\)/, image ? "vec4 smoke(vec2 fragCoord)" : "void main()");
  if (image) code = code.replace(/fragColor\s*=\s*col;/, "return col;");
  const samplers = Array.from({ length: channels }, (_, i) => `UNI sampler2D iChannel${i};\n`).join("");
  return `UNI float resX;
UNI float resY;
UNI float time;
UNI float bpm; // range 0 200
${samplers}{{MODULES_HEAD}}

#define iResolution vec3(resX, resY, 1.0)
${image ? "" : "#define fragCoord gl_FragCoord.xy\n#define fragColor outColor\n"}#define iTime (time * bpm / 60.0)
#define iMouse vec4(0.0)
#define iFrame int(time * 60.0)

${code}
${image ? `
// the key: the smoke's brightness as alpha (the colour unpremultiplied: the blending multiplies it again)
void main()
{
    vec3 c = clamp(smoke(gl_FragCoord.xy).rgb, 0.0, 1.0);
    float a = max(c.r, max(c.g, c.b));
    {{MODULE_COLOR}}
    outColor = vec4(a > 0.0 ? c / a : c, a);
}
` : ""}`;
}

function smokePatch(): unknown {
  const p = new PatchBuilder();
  const loop = p.op("Ops.Gl.MainLoop_v2", { Transparent: true });
  const seq = p.op("Ops.Trigger.Sequence");
  const canvas = p.op("Ops.Gl.CanvasInfo");
  const timer = p.op("Ops.Anim.Timer_v2");
  const none = p.op("Ops.Gl.BlendMode", { Blendmode: "None" });
  const passes = p.op("Ops.Trigger.Sequence");
  p.link(loop, "trigger", seq, "exe").link(seq, "trigger 0", none, "Render").link(none, "Next", passes, "exe");
  const shaderOp = (frag: string) => {
    const sh = p.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": frag, bpm: BPM });
    p.link(timer, "Time", sh, "time").link(canvas, "width", sh, "resX").link(canvas, "height", sh, "resY");
    return sh;
  };
  const rtt: Record<string, string> = {};
  const sh: Record<string, string> = {};
  ["bufferA", "bufferB", "bufferC", "bufferD"].forEach((tab, i) => {
    const t = p.op("Ops.Gl.RenderToTexture_v3", { "Pixel Format": "RGBA 16bit float", filter: "linear", Wrap: "Clamp", Depth: false });
    const s = shaderOp(fluidFrag(tab, tab === "bufferD" ? 2 : 1));
    const rect = p.op("Ops.Gl.Meshes.FullscreenRectangle_v2");
    p.link(passes, "trigger " + i, t, "render").link(t, "trigger", s, "render").link(s, "trigger", rect, "render");
    rtt[tab] = t;
    sh[tab] = s;
  });
  // D's last frame (it reads itself)
  const copy = p.op("Ops.Gl.Textures.CopyTexture_v3", { "Pixel Format": "RGBA 16bit float", filter: "linear" });
  p.link(passes, "trigger 4", copy, "render").link(rtt.bufferD, "texture", copy, "Texture");
  // A <- C (last frame), B <- A, C <- B, D <- A and D (last frame)
  p.link(rtt.bufferC, "texture", sh.bufferA, "iChannel0").link(rtt.bufferA, "texture", sh.bufferB, "iChannel0");
  p.link(rtt.bufferB, "texture", sh.bufferC, "iChannel0").link(rtt.bufferA, "texture", sh.bufferD, "iChannel0");
  p.link(copy, "texture_out", sh.bufferD, "iChannel1");
  const img = shaderOp(fluidFrag("image", 1, true));
  const rect = p.op("Ops.Gl.Meshes.FullscreenRectangle_v2");
  p.link(seq, "trigger 1", img, "render").link(img, "trigger", rect, "render").link(rtt.bufferD, "texture", img, "iChannel0");
  return p.json();
}

const KEYS: Key[] = [
  [25, "key-smoke", [], smokePatch],
  [26, "key-logo-neoscon", [["neos_conference_negative_light@2x.png.png", "neoscon.png"]], logo("neoscon.png", 0.8)],
  [27, "key-logo-sandstorm", [["Sandstorm_Logo_2024_white.png", "sandstorm.png"]], logo("sandstorm.png", 0.8)],
  // openrndr's text layer: the text in Source Code Pro Bold, centred on every panel
  [29, "key-text", [["SourceCodePro-Bold.otf", "SourceCodePro-Bold.otf"]], () => keyPatch((p, shader) => {
    p.op("Ops.Html.FontFile_v2", { file: "SourceCodePro-Bold.otf", family: "SourceCodePro" });
    const t = p.op("Ops.Gl.Textures.TextTexture_v6", {
      text: "NEOSCON", "Draw Mesh": false, font: "SourceCodePro", weight: "bold", fontSize: 100, "background A": 0, filter: "mipmap",
    });
    p.link(t, "texture", shader, "tex").link(t, "Aspect", shader, "texW");
    // the text is the patch variable "text" (the switcher's SEL strip shows it as a text field)
    p.op("Ops.Vars.VarSetString_v2", { Value: "NEOSCON", Variable: "text" });
    p.link(p.op("Ops.Vars.VarGetString", { Variable: "text" }), "Value", t, "text");
    return t;
  }, { size: 0.9, posX: 0.5, posY: 0.55 })],
  // openrndr's video layer: DROP.mov (a white splash on black) on every panel, keyed by its brightness; once each time it
  // goes on air (the control "loop" repeats it)
  [30, "key-video-drop", [["DROP.mov", "DROP.mov"]], () => keyPatch((p, shader) => {
    const v = p.op("Ops.Gl.Textures.VideoTexture_v4", { file: "DROP.mov", play: true, loop: false });
    p.link(v, "texture", shader, "tex").link(v, "Width", shader, "texW").link(v, "Height", shader, "texH");
    return [v, "Update"];
  }, { size: 1, posX: 0.5, posY: 0.5, lumaKey: 1 })],
];

// ---- write -----------------------------------------------------------------------------------------------------

/** number, name, its patch (made only if it is written) */
type Scene = [number, string, () => unknown];
const scenes: Scene[] = [
  ...TIXY.map((s): Scene => [s.n, `tixy-${s.name}`, () => patch(tixyFrag(s), tixyValues(s, BPM), "tixy")]),
  ...SHADERTOY.map(([n, name, dir, fixes]): Scene => [n, name, () => patch(shadertoyFrag(dir, fixes), { bpm: BPM }, "plain")]),
  ...SHADERTOY_AUDIO.map(([n, name, dir, fixes]): Scene => [n, name, () => patch(shadertoyFrag(dir, fixes, true), { bpm: BPM }, "audio")]),
];
const wanted = (name: string) => !only || only.some((f) => name.includes(f));

/** the showcase's group of scene `n` (1..) */
const groupOf = (n: number) => (n <= 11 ? "led-tixy" : n <= 16 ? "led-scenes" : n <= 24 ? "led-audio" : "keys-logos");
// (written over what is there: the pictures on the buttons, the show's other groups, show.json and state.json stay)
/** The folder of scene `n` called `name`, made. */
function sceneDir(n: number, name: string): string {
  const dir = join(out, groupOf(n), `${String(n).padStart(2, "0")}-${name}`);
  mkdirSync(dir, { recursive: true });
  return dir;
}
let written = 0;
for (const [n, name, make] of scenes) {
  if (!wanted(name)) continue;
  writeFileSync(join(sceneDir(n, name), "patch.json"), JSON.stringify(make(), null, 1) + "\n");
  written++;
}
for (const [n, name, files, make] of KEYS) {
  if (!wanted(name)) continue;
  const dir = sceneDir(n, name);
  for (const [from, to] of files) copyFileSync(join(src, from), join(dir, to));
  writeFileSync(join(dir, "patch.json"), JSON.stringify(make(), null, 1) + "\n");
  written++;
}
console.log(`wrote ${written} scenes to ${out}`);
