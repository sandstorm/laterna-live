// Generates shows/bauchbinde: lower thirds (Bauchbinden) as key patches for the switcher's downstream keys, on a
// 1920x1080 bus (show.json), plus two background scenes to key them over.
//
//   node tools/bauchbinde-show.ts [<out dir>]      (mise r show:bauchbinde)
//
// Every lower third is a transparent MainLoop_v2 (the key is its alpha) drawing one fragment shader over the frame:
// two TextTexture_v6 ops draw the texts, which are the patch variables "name" and "role" (VarSetString_v2 holds each,
// VarGetString feeds its TextTexture: the switcher's SEL strip shows them as text fields), the shader lays them out and
// animates them in from the patch's time (Timer_v2). The switcher starts a key from its first frame each time it goes
// on air, so the animation plays every time; it goes off with the key's cut or fade. Sizes are in pixels of a
// 1080-line frame and scale with the output height. Colours are ports of the shader op ("accent X/Y/Z" ...).
//
// NeosCon styles use the NeosCon colours (navy #26224B, lilac grey #B8B7C4) and Source Code Pro Bold (copied from
// shows/neoscon); the neutral ones Arial (Liberation Sans on Linux) in broadcast colours.
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { PatchBuilder } from "../conformance/lib/patch.ts";

const root = new URL("..", import.meta.url).pathname;
const out = process.argv[2] || join(root, "shows/bauchbinde");
const FONT = join(root, "shows/neoscon/29-key-text/SourceCodePro-Bold.otf");

type Uniforms = Record<string, number | string | boolean>;

/** shared GLSL: P = this pixel in 1080-line units (y up), W = frame width in those units, text sampling, easing */
const HEAD = `IN vec2 texCoord;
UNI float time;
UNI float resX;
UNI float resY;
UNI sampler2D nameTex;
UNI float nameAspect;
UNI sampler2D roleTex;
UNI float roleAspect;
{{MODULES_HEAD}}

// TextTexture's texture is the line box: its height is the font size plus padding; texts are drawn by that height
float textA(sampler2D t, float aspect, vec2 P, vec2 origin, float h)
{
    vec2 uv = (P - origin) / vec2(h * max(aspect, 1e-3), h);
    if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) return 0.0;
    return texture(t, uv).a;
}
float textW(float aspect, float h) { return h * aspect; }
// 0..1 from t0 over d seconds, eased out
float ease(float t0, float d) { float x = clamp((time - t0) / d, 0.0, 1.0); return 1.0 - pow(1.0 - x, 3.0); }
float box(vec2 P, vec2 lo, vec2 hi) { return step(lo.x, P.x) * step(lo.y, P.y) * step(P.x, hi.x) * step(P.y, hi.y); }
// premultiplied "over": colour c with coverage a over pm
vec4 over(vec4 pm, vec3 c, float a) { return vec4(c * a, a) + pm * (1.0 - a); }
`;

const MAIN_START = `
void main()
{
    float u = resY / 1080.0;
    vec2 P = vec2(texCoord.x, 1.0 - texCoord.y) * vec2(resX, resY) / u;
    float W = resX / u;
    vec4 pm = vec4(0.0);
`;
const MAIN_END = `
    vec4 col = vec4(pm.a > 0.0 ? pm.rgb / pm.a : vec3(0.0), pm.a);
    {{MODULE_COLOR}}
    outColor = col;
}
`;

const NAVY = { "bar X": 0x26 / 255, "bar Y": 0x22 / 255, "bar Z": 0x4b / 255 };
const LILAC = { "accent X": 0xb8 / 255, "accent Y": 0xb7 / 255, "accent Z": 0xc4 / 255 };

interface Style {
  name: string;
  neoscon: boolean;
  /** uniforms (declarations) */
  uniforms: string;
  values: Uniforms;
  body: string;
  nameText: string;
  roleText: string;
}

const STYLES: Style[] = [
  {
    // a navy bar wipes in from the left behind a lilac edge; the name slides in, the role follows
    name: "neoscon-bar",
    neoscon: true,
    uniforms: "UNI vec3 bar; // color\nUNI vec3 accent; // color\nUNI float opacity; // range 0 1\n",
    values: { ...NAVY, ...LILAC, opacity: 0.92 },
    nameText: "Alex Beispiel",
    roleText: "Neos Core Team",
    body: `
    float x0 = 110.0, y0 = 120.0, nameH = 78.0, roleH = 46.0, pad = 34.0;
    float bw = max(textW(nameAspect, nameH), textW(roleAspect, roleH)) + 2.0 * pad;
    float edge = ease(0.0, 0.35);
    pm = over(pm, accent, box(P, vec2(x0 - 12.0, y0), vec2(x0, y0 + 150.0 * edge)));
    float wipe = ease(0.2, 0.55);
    pm = over(pm, bar, opacity * box(P, vec2(x0, y0), vec2(x0 + bw * wipe, y0 + 150.0)));
    float clip = step(P.x, x0 + bw * wipe);
    float n = ease(0.45, 0.5);
    pm = over(pm, vec3(1.0), clip * n * textA(nameTex, nameAspect, P, vec2(x0 + pad - 40.0 * (1.0 - n), y0 + 64.0), nameH));
    float r = ease(0.65, 0.5);
    pm = over(pm, accent, clip * r * textA(roleTex, roleAspect, P, vec2(x0 + pad - 40.0 * (1.0 - r), y0 + 18.0), roleH));`,
  },
  {
    // a lilac line grows from the left; the name rises out of it (masked at the line), the role drops below it
    name: "neoscon-line",
    neoscon: true,
    uniforms: "UNI vec3 bar; // color\nUNI vec3 accent; // color\nUNI float plate; // range 0 1\n",
    values: { ...NAVY, ...LILAC, plate: 0.75 },
    nameText: "Alex Beispiel",
    roleText: "Talk: Content Repository 2.0",
    body: `
    float x0 = 120.0, lineY = 190.0, nameH = 84.0, roleH = 46.0;
    float lw = max(textW(nameAspect, nameH), textW(roleAspect, roleH)) + 40.0;
    float g = ease(0.0, 0.6);
    // a soft navy plate behind it all
    float pl = ease(0.0, 0.4) * plate * smoothstep(0.0, 60.0, P.x - x0 + 60.0) * smoothstep(0.0, 120.0, x0 + lw * g + 80.0 - P.x)
             * box(P, vec2(x0 - 60.0, lineY - 110.0), vec2(x0 + lw + 80.0, lineY + 120.0));
    pm = over(pm, bar, pl);
    float n = ease(0.35, 0.55);
    pm = over(pm, vec3(1.0), step(lineY + 4.0, P.y) * textA(nameTex, nameAspect, P, vec2(x0, lineY + 6.0 - 90.0 * (1.0 - n)), nameH));
    float r = ease(0.55, 0.55);
    pm = over(pm, accent, step(P.y, lineY - 4.0) * textA(roleTex, roleAspect, P, vec2(x0, lineY - 62.0 + 70.0 * (1.0 - r)), roleH));
    pm = over(pm, accent, box(P, vec2(x0, lineY - 2.5), vec2(x0 + lw * g, lineY + 2.5)));`,
  },
  {
    // no plate: white text with a soft navy shadow, fading up
    name: "neoscon-minimal",
    neoscon: true,
    uniforms: "UNI vec3 bar; // color\nUNI vec3 accent; // color\n",
    values: { ...NAVY, ...LILAC },
    nameText: "Alex Beispiel",
    roleText: "NEOSCON 2027",
    body: `
    float x0 = 120.0, nameH = 84.0, roleH = 44.0;
    float n = ease(0.0, 0.7), r = ease(0.25, 0.7);
    vec2 no = vec2(x0, 150.0 - 30.0 * (1.0 - n)), ro = vec2(x0 + 4.0, 110.0 - 30.0 * (1.0 - r));
    // shadow: the text's coverage blurred (a few taps), offset down right
    float sh = 0.0;
    for (int i = 0; i < 8; i++)
    {
        float a = float(i) * 0.785398;
        vec2 o = vec2(4.0, -4.0) + 5.0 * vec2(cos(a), sin(a));
        sh += textA(nameTex, nameAspect, P - o, no, nameH) * n + textA(roleTex, roleAspect, P - o, ro, roleH) * r;
    }
    pm = over(pm, bar, clamp(sh / 8.0, 0.0, 1.0) * 0.8);
    pm = over(pm, vec3(1.0), n * textA(nameTex, nameAspect, P, no, nameH));
    pm = over(pm, accent, r * textA(roleTex, roleAspect, P, ro, roleH));`,
  },
  {
    // classic TV: a white name bar, a coloured role bar under it, wiping in one after the other
    name: "neutral-classic",
    neoscon: false,
    uniforms: "UNI vec3 accent; // color\nUNI vec3 ink; // color\n",
    values: { "accent X": 0.78, "accent Y": 0.07, "accent Z": 0.12, "ink X": 0.08, "ink Y": 0.08, "ink Z": 0.1 },
    nameText: "Jamie Muster",
    roleText: "Moderation",
    body: `
    float x0 = 140.0, nameH = 70.0, roleH = 44.0, pad = 26.0;
    float nw = textW(nameAspect, nameH) + 2.0 * pad, rw = textW(roleAspect, roleH) + 2.0 * pad;
    float a = ease(0.0, 0.45), b = ease(0.2, 0.45);
    vec2 nlo = vec2(x0, 170.0), nhi = vec2(x0 + nw * a, 170.0 + 80.0);
    vec2 rlo = vec2(x0, 118.0), rhi = vec2(x0 + rw * b, 118.0 + 52.0);
    pm = over(pm, vec3(1.0), box(P, nlo, nhi));
    pm = over(pm, ink, box(P, nlo, nhi) * textA(nameTex, nameAspect, P, vec2(x0 + pad, 170.0 + 6.0), nameH));
    pm = over(pm, accent, box(P, rlo, rhi));
    pm = over(pm, vec3(1.0), box(P, rlo, rhi) * textA(roleTex, roleAspect, P, vec2(x0 + pad, 118.0 + 4.0), roleH));`,
  },
  {
    // an accent block slides in; the texts come out from behind it
    name: "neutral-block",
    neoscon: false,
    uniforms: "UNI vec3 accent; // color\nUNI vec3 plateColor;\nUNI float plate; // range 0 1\n",
    values: { "accent X": 0.0, "accent Y": 0.55, "accent Z": 0.9, "plateColor X": 0.05, "plateColor Y": 0.06, "plateColor Z": 0.08, plate: 0.8 },
    nameText: "Jamie Muster",
    roleText: "Head of Engineering, Example GmbH",
    body: `
    float y0 = 110.0, h = 140.0, nameH = 70.0, roleH = 42.0;
    float blockW = 24.0;
    float s = ease(0.0, 0.45);
    float bx = mix(-blockW, 120.0, s);
    float tw = max(textW(nameAspect, nameH), textW(roleAspect, roleH)) + 60.0;
    float o = ease(0.3, 0.6);
    float right = bx + blockW + tw * o;
    pm = over(pm, plateColor, plate * box(P, vec2(bx + blockW, y0), vec2(right, y0 + h)));
    float behind = step(bx + blockW, P.x);
    pm = over(pm, vec3(1.0), behind * textA(nameTex, nameAspect, P, vec2(bx + blockW + 28.0 - tw * (1.0 - o), y0 + 58.0), nameH));
    pm = over(pm, vec3(0.8), behind * textA(roleTex, roleAspect, P, vec2(bx + blockW + 30.0 - tw * (1.0 - o), y0 + 16.0), roleH));
    pm = over(pm, accent, box(P, vec2(bx, y0), vec2(bx + blockW, y0 + h)));`,
  },
  {
    // news style: a full-width bar rises from the bottom edge, the name and the role on one line
    name: "neutral-news",
    neoscon: false,
    uniforms: "UNI vec3 accent; // color\nUNI vec3 bar; // color\n",
    values: { "accent X": 0.95, "accent Y": 0.7, "accent Z": 0.1, "bar X": 0.06, "bar Y": 0.09, "bar Z": 0.16 },
    nameText: "Jamie Muster",
    roleText: "live aus Dresden",
    body: `
    float h = 96.0, nameH = 62.0, roleH = 50.0;
    float up = ease(0.0, 0.45);
    float top = 60.0 + h * up;
    pm = over(pm, bar, 0.94 * box(P, vec2(0.0, 60.0), vec2(W, top)));
    pm = over(pm, accent, box(P, vec2(0.0, top - 6.0), vec2(W * ease(0.15, 0.6), top)));
    float clip = box(P, vec2(0.0, 60.0), vec2(W, top - 6.0));
    float t = ease(0.35, 0.45);
    float x0 = 120.0;
    float y = 60.0 + (h - 6.0 - nameH) * 0.5 - 50.0 * (1.0 - t);
    pm = over(pm, vec3(1.0), clip * textA(nameTex, nameAspect, P, vec2(x0, y), nameH));
    float rx = x0 + textW(nameAspect, nameH) + 36.0;
    pm = over(pm, accent, clip * box(P, vec2(rx - 18.0, y + 12.0), vec2(rx - 14.0, y + nameH - 12.0)));
    pm = over(pm, vec3(0.85), clip * textA(roleTex, roleAspect, P, vec2(rx, y + 4.0), roleH));`,
  },
];

function lowerThird(s: Style): unknown {
  const p = new PatchBuilder();
  const loop = p.op("Ops.Gl.MainLoop_v2", { Transparent: true });
  const seq = p.op("Ops.Trigger.Sequence");
  const canvas = p.op("Ops.Gl.CanvasInfo");
  const timer = p.op("Ops.Anim.Timer_v2");
  const font = s.neoscon ? "SourceCodePro" : "Arial";
  if (s.neoscon) p.op("Ops.Html.FontFile_v2", { file: "SourceCodePro-Bold.otf", family: "SourceCodePro" });
  const text = (t: string, weight: string) =>
    p.op("Ops.Gl.Textures.TextTexture_v6", {
      text: t, "Draw Mesh": false, font, weight, fontSize: 100, align: "left", "background A": 0, filter: "mipmap",
      "Auto Line Breaks": false,
    });
  const name = text(s.nameText, "bold");
  const role = text(s.roleText, s.neoscon ? "bold" : "normal");
  // the texts are patch variables: text fields in the switcher's SEL strip
  for (const [v, value, tt] of [["name", s.nameText, name], ["role", s.roleText, role]] as const) {
    p.op("Ops.Vars.VarSetString_v2", { Value: value, Variable: v });
    p.link(p.op("Ops.Vars.VarGetString", { Variable: v }), "Value", tt, "text");
  }
  const shader = p.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": HEAD + s.uniforms + MAIN_START + s.body + MAIN_END, ...s.values });
  const rect = p.op("Ops.Gl.Meshes.FullscreenRectangle_v2");
  p.link(loop, "trigger", seq, "exe").link(seq, "trigger 0", name, "Render").link(name, "Next", role, "Render");
  p.link(seq, "trigger 1", shader, "render").link(shader, "trigger", rect, "render");
  p.link(timer, "Time", shader, "time").link(canvas, "width", shader, "resX").link(canvas, "height", shader, "resY");
  p.link(name, "texture", shader, "nameTex").link(name, "Aspect", shader, "nameAspect");
  p.link(role, "texture", shader, "roleTex").link(role, "Aspect", shader, "roleAspect");
  return p.json();
}

/** backgrounds to key over: a slow gradient and a grey studio-like vignette with moving light */
const BACKGROUNDS: [string, string][] = [
  ["bg-gradient", `
    vec2 q = texCoord;
    vec3 a = vec3(0.10, 0.12, 0.30), b = vec3(0.45, 0.20, 0.45), c = vec3(0.05, 0.35, 0.45);
    float t = time * 0.15;
    vec3 col3 = mix(mix(a, b, q.x + 0.3 * sin(t + q.y * 3.0)), c, q.y * 0.6 + 0.2 * cos(t * 1.3 + q.x * 2.0));`],
  ["bg-studio", `
    vec2 q = texCoord - 0.5;
    q.x *= resX / resY;
    vec2 l = vec2(0.5 * sin(time * 0.3), 0.15 * cos(time * 0.21));
    float v = 0.18 + 0.5 * exp(-3.0 * dot(q - l, q - l)) - 0.25 * dot(q, q);
    vec3 col3 = vec3(v * 0.95, v, v * 1.05);`],
];

function background(body: string): unknown {
  const frag = `IN vec2 texCoord;
UNI float time;
UNI float resX;
UNI float resY;
{{MODULES_HEAD}}

void main()
{
${body}
    vec4 col = vec4(col3, 1.0);
    {{MODULE_COLOR}}
    outColor = col;
}
`;
  const p = new PatchBuilder();
  const loop = p.op("Ops.Gl.MainLoop_v2");
  const canvas = p.op("Ops.Gl.CanvasInfo");
  const timer = p.op("Ops.Anim.Timer_v2");
  const shader = p.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": frag });
  const rect = p.op("Ops.Gl.Meshes.FullscreenRectangle_v2");
  p.link(loop, "trigger", shader, "render").link(shader, "trigger", rect, "render");
  p.link(timer, "Time", shader, "time").link(canvas, "width", shader, "resX").link(canvas, "height", shader, "resY");
  return p.json();
}

// ---- write -----------------------------------------------------------------------------------------------------

const bus = join(out, "video");
// layout.json (the control page's sections, columns and stars) and the routing in show.json ("outputs", set on the
// Outputs page) are the operator's: kept
const layout = existsSync(join(bus, "layout.json")) ? readFileSync(join(bus, "layout.json")) : null;
// the show's state (<show>/state.json; before: <show>/layout.json, version 3) too
const showLayout = existsSync(join(out, "layout.json")) ? readFileSync(join(out, "layout.json")) : null;
const showState = existsSync(join(out, "state.json")) ? readFileSync(join(out, "state.json")) : null;
let outputs: unknown[] = [];
try { outputs = JSON.parse(readFileSync(join(out, "show.json"), "utf8")).outputs ?? []; } catch {}
rmSync(out, { recursive: true, force: true });
mkdirSync(bus, { recursive: true });
writeFileSync(join(out, "show.json"), JSON.stringify({ mes: [{ name: "VIDEO", folder: "video", width: 1920, height: 1080 }], outputs }, null, 2) + "\n");
let n = 0;
const dir = (name: string) => {
  const d = join(bus, `${String(++n).padStart(2, "0")}-${name}`);
  mkdirSync(d, { recursive: true });
  return d;
};
for (const [name, body] of BACKGROUNDS) writeFileSync(join(dir(name), "patch.json"), JSON.stringify(background(body), null, 1) + "\n");
for (const s of STYLES) {
  const d = dir(`lt-${s.name}`);
  if (s.neoscon) copyFileSync(FONT, join(d, "SourceCodePro-Bold.otf"));
  writeFileSync(join(d, "patch.json"), JSON.stringify(lowerThird(s), null, 1) + "\n");
}
if (layout) writeFileSync(join(bus, "layout.json"), layout);
if (showLayout) writeFileSync(join(out, "layout.json"), showLayout);
if (showState) writeFileSync(join(out, "state.json"), showState);
console.log(`wrote ${BACKGROUNDS.length} backgrounds and ${STYLES.length} lower thirds to ${bus}`);
