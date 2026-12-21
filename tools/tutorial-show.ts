// Generates tutorial/show, the lesson patches of the show-visuals tutorial (tutorial/README.md), and the groups brand and
// looks of shows/showcase (its README.md): one cables patch per lesson or look, in group folders. A show without a
// show.json gets one (a 1080p ME with keys and one for an LED wall, each with an HDMI output window).
//
//   node tools/tutorial-show.ts [<names, comma separated> | all] [<out dir>]      (mise r tutorial:show)
//
// With names only those are written; with an out dir both shows go there (to try one look).
//
// Each lesson is built from cables core ops only (what you would drag into the editor), laid out top to bottom with
// Ops.Ui.Comment_v2 notes beside the parts they explain, so the patch reads like a page of the guide when opened in
// the editor (`laterna tutorial/show`, then "edit"). Values a show operator would change are patch
// variables (VarSetNumber_v2 / VarSetString_v2): they are the switcher's SEL controls. The show's state.json (the
// operator's columns, roles and values) is kept when regenerating; a new one gives the KEYS lessons the role key.
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { EASE, PatchBuilder, type PortValue } from "../conformance/lib/patch.ts";
import { NEOS, SAND, vec3, type Look } from "./tutorial-looks/look.ts";
import { LOOKS } from "./tutorial-looks/index.ts";

const root = new URL("..", import.meta.url).pathname;
/** only these (their names), null: all */
const only = process.argv[2] && process.argv[2] !== "all" ? process.argv[2].split(",") : null;
/** where the two shows are written */
const out = process.argv[3] || root;
const FONT = join(root, "shows/showcase/keys-logos/29-key-text/SourceCodePro-Bold.otf");
const LOGO = join(root, "shows/showcase/keys-logos/26-key-logo-neoscon/neoscon.png");
const SANDSTORM = join(root, "shows/showcase/keys-logos/27-key-logo-sandstorm/sandstorm.png");

/** a line broken at spaces into lines of at most `n` characters */
function wrap(line: string, n: number): string[] {
  const out: string[] = [];
  let cur = "";
  for (const w of line.split(" ")) {
    if (cur && cur.length + 1 + w.length > n) { out.push(cur); cur = w; } else cur = cur ? cur + " " + w : w;
  }
  return [...out, cur];
}

// ---- a lesson: a patch builder that lays its ops out in areas ---------------------------------------------------

/** grid inside a part: column width and row height of ops */
const COL = 340, ROW = 70;
/** notes are wrapped at this many characters */
const NOTE_CHARS = 64;
/** area layout: an op's size, a viz op's height, the area's title bar, its padding, the gap between areas,
 *  a note's character width and line height (editor units) */
const OP_W = 300, OP_H = 40, VIZ_H = 180, AREA_TITLE = 90, PAD = 50, GAP = 100, CHAR_W = 8.5, LINE_H = 26;
/** the flow inside a part: space between two steps (rows) and between ops side by side */
const STEP = 110, SIDE = 40;
/** ops wider than OP_W in the editor (many ports) */
const WIDE: Record<string, number> = { "Ops.Gl.Shader.CustomShader_v2": 460, "Ops.Trigger.Sequence": 380, "Ops.Gl.ImageCompose.Gradient_v2": 380,
  "Ops.Gl.Textures.TextTexture_v6": 380, "Ops.WebAudio.AudioAnalyzer_v2": 340, "Ops.Gl.ImageCompose.ImageCompose_v4": 340 };

const lines = (text: string) => (text.trim() ? text.trim().split(/\n\s*/).flatMap((l) => wrap(l, NOTE_CHARS)) : []);

/**
 * A lesson patch. It is written as an intro (comments at the top) and parts: `part(title, text)` opens a part, and
 * every op made after it belongs to that part until the next one. In the patch each part is an Area (a titled box)
 * holding its ops, laid out with `at(col, row)` inside the part, and its explanation beside them. The areas are
 * stacked top to bottom in the order written.
 */
class Lesson {
  p = new PatchBuilder();
  #col = 0;
  #row = 0;
  /** files copied next to the patch: [source, name] */
  files: [string, string][] = [];
  #intros: { title: string; text: string[] }[] = [];
  #parts: { title: string; text: string[]; ops: string[] }[] = [];
  /** grid cells taken in the current part ("col,row"): an op never lands on another, it moves down a row */
  #taken = new Set<string>();

  /** the next ops go into column `col` from row `row` down (inside the current part) */
  at(col: number, row: number): this {
    this.#col = col;
    this.#row = row;
    return this;
  }
  /** a comment at the top of the patch, above the parts: what the lesson is about */
  intro(title: string, text: string): this {
    this.#intros.push({ title, text: lines(text) });
    return this;
  }
  /** a new part: an area titled `title`, with `text` beside its ops */
  part(title: string, text: string): this {
    this.#parts.push({ title, text: lines(text), ops: [] });
    this.#taken.clear();
    return this.at(0, 0);
  }
  op(name: string, values: Record<string, PortValue> = {}): string {
    const id = this.p.op(name, values);
    while (this.#taken.has(`${this.#col},${this.#row}`)) this.#row++;
    this.#taken.add(`${this.#col},${this.#row}`);
    (this.p.ops.at(-1) as any).uiAttribs = { translate: { x: this.#col * COL, y: this.#row * ROW } };
    // a viz op draws its picture below its title: it takes a few rows
    this.#row += name.startsWith("Ops.Ui.Viz") && name !== "Ops.Ui.VizNumber" ? Math.ceil(VIZ_H / ROW) : 1;
    if (!this.#parts.length) throw new Error(`${name}: an op before the first part`);
    this.#parts.at(-1)!.ops.push(id);
    return id;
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
  /** a patch variable (an SEL control in the switcher) and an op reading it: returns the reader (out port "Value").
   *  A range goes into the setting op's title ("speed  range 0 4"): the switcher makes the control a slider. */
  number(name: string, value: number, range?: [number, number]): string {
    this.op("Ops.Vars.VarSetNumber_v2", { Value: value, Variable: name });
    if (range) (this.p.ops.at(-1) as any).uiAttribs.title = `${name}  range ${range[0]} ${range[1]}`;
    return this.op("Ops.Vars.VarGetNumber_v2", { Variable: name });
  }
  text(name: string, value: string): string {
    this.op("Ops.Vars.VarSetString_v2", { Value: value, Variable: name });
    return this.op("Ops.Vars.VarGetString", { Variable: name });
  }
  /** a UI op (comment, area) at a place, outside the parts */
  #ui(name: string, values: Record<string, PortValue>, x: number, y: number, attribs: Record<string, unknown> = {}) {
    this.p.op(name, values);
    (this.p.ops.at(-1) as any).uiAttribs = { translate: { x, y }, ...attribs };
  }
  json() {
    const byId = new Map((this.p.ops as any[]).map((o) => [o.id, o]));
    const width = (text: string[]) => Math.max(0, ...text.map((l) => l.length)) * CHAR_W;
    let y = 0;
    for (const n of this.#intros) {
      this.#ui("Ops.Ui.Comment_v2", { title: n.title, text: n.text.join("\n") }, 0, y);
      y += 80 + n.text.length * LINE_H + GAP;
    }
    // Each part: an area with its explanation on top and its ops below, in the flow.
    // Main parts (run by the frame's trigger) go top to bottom; a part that takes a texture from the part before it
    // (the picture rendering on: ImageCompose -> the FullscreenRectangle drawing it) goes right of it, a further column.
    // Helper parts (only numbers or textures for others, nothing triggers them: a variable and its timer, keyframes,
    // the logo textures) go in a column left of the main ones, beside the part they feed.
    const partOf = new Map<string, number>();
    this.#parts.forEach((p, k) => p.ops.forEach((id) => partOf.set(id, k)));
    const linksInto = (k: number) => this.#parts[k].ops.flatMap((id) => byId.get(id).portsIn.flatMap((p: any) => p.links ?? []))
      .filter((l: any) => partOf.get(l.objOut) !== k);
    const TRIGGER = /^(trigger( \d+)?|next|trigger out|exe)$/i;
    const helper = this.#parts.map((_, k) => k > 0 && !linksInto(k).some((l: any) => TRIGGER.test(l.portOut)));
    const prevMain = (k: number) => { for (let m = k - 1; m >= 0; m--) if (!helper[m]) return m; return -1; };
    const texFrom = (k: number) => linksInto(k).some((l: any) => /texture/i.test(l.portOut) && partOf.get(l.objOut) === prevMain(k));
    type Laid = { w: number; h: number; local: Map<string, [number, number]>; own: any[] };
    const laid: Laid[] = this.#parts.map((part) => {
      const own = part.ops.map((id) => byId.get(id));
      const inPart = new Set(part.ops);
      const tall = (o: any) => o.objName.startsWith("Ops.Ui.Viz") && o.objName !== "Ops.Ui.VizNumber";
      // the flow: an op one step below every op of this part it gets something from (a link, or the variable it reads)
      const from = new Map<string, Set<string>>(part.ops.map((id) => [id, new Set<string>()]));
      const varOf = (o: any) => o.portsIn.find((p: any) => p.name === "Variable")?.value;
      for (const o of own) {
        for (const p of o.portsIn) for (const l of p.links ?? []) if (inPart.has(l.objOut)) from.get(o.id)!.add(l.objOut);
        if (/VarGet/.test(o.objName)) for (const w of own) if (/VarSet/.test(w.objName) && varOf(w) === varOf(o)) from.get(o.id)!.add(w.id);
      }
      const step = new Map<string, number>();
      const stepOf = (id: string, seen = new Set<string>()): number => {
        if (step.has(id)) return step.get(id)!;
        if (seen.has(id)) return 0;
        seen.add(id);
        const v = Math.max(-1, ...[...from.get(id)!].map((p) => stepOf(p, seen))) + 1;
        step.set(id, v);
        return v;
      };
      own.forEach((o) => stepOf(o.id));
      const rows: any[][] = [];
      for (const o of own) (rows[step.get(o.id)!] ??= []).push(o);
      // positions inside the area (origin: its top left)
      const noteH = part.text.length ? 80 + part.text.length * LINE_H : 0;
      const top = part.text.length ? PAD + noteH + 30 : AREA_TITLE;
      const cx = new Map<string, number>();
      const local = new Map<string, [number, number]>();
      let rowY = top, opsW = 0;
      rows.forEach((row) => {
        const want = (o: any) => { const xs = [...from.get(o.id)!].map((p) => cx.get(p)!).filter((v) => v !== undefined); return xs.length ? xs.reduce((s, v) => s + v, 0) / xs.length : Infinity; };
        const order = row.map((o, i) => ({ o, w: want(o), i })).sort((p, q) => (p.w === q.w ? p.i - q.i : p.w === Infinity ? 1 : q.w === Infinity ? -1 : p.w - q.w));
        let ox = PAD;
        for (const { o, w } of order) {
          const wd = WIDE[o.objName] ?? OP_W;
          if (w !== Infinity) ox = Math.max(ox, w - OP_W / 2);
          local.set(o.id, [ox, rowY]);
          cx.set(o.id, ox + OP_W / 2);
          ox += wd + SIDE;
          opsW = Math.max(opsW, ox - SIDE - PAD);
        }
        rowY += (row.some(tall) ? VIZ_H : OP_H) + STEP - OP_H;
      });
      const w = PAD + Math.max(opsW, width(part.text), part.text.length ? part.title.length * 22 : 0) + PAD;
      const h = (own.length ? rowY - (STEP - OP_H) : top) + PAD;
      return { w, h, local, own };
    });
    const put = (k: number, x: number, y: number) => {
      const part = this.#parts[k], { w, h, local, own } = laid[k];
      for (const o of own) { const [lx, ly] = local.get(o.id)!; Object.assign(o.uiAttribs.translate, { x: x + lx, y: y + ly }); }
      // the explanation under its own title; the area has a title only when there is no explanation
      if (part.text.length) this.#ui("Ops.Ui.Comment_v2", { title: part.title, text: part.text.join("\n") }, x + PAD, y + PAD);
      const title = part.text.length ? "" : part.title;
      this.#ui("Ops.Ui.Area", { Title: title }, x, y, { hasArea: true, comment_title: title || " ", title, area: { w, h, id: `area${k}` } });
    };
    const left = Math.max(0, ...laid.filter((_, k) => helper[k]).map((l) => l.w));
    const mainX = left ? left + GAP : 0;
    const at = new Map<number, number>();
    let x = mainX, rowH = 0, first = true;
    laid.forEach((l, k) => {
      if (helper[k]) return;
      if (!first && !texFrom(k)) { x = mainX; y += rowH + GAP; rowH = 0; }
      first = false;
      put(k, x, y);
      at.set(k, y);
      x += l.w + GAP;
      rowH = Math.max(rowH, l.h);
    });
    // helpers beside the first main part using them (else the main part before them), right-aligned to the main column
    let below = -Infinity;
    laid.forEach((l, k) => {
      if (!helper[k]) return;
      const users = this.#parts.map((_, m) => m).filter((m) => !helper[m] && linksInto(m).some((ln: any) => partOf.get(ln.objOut) === k));
      const near = users[0] ?? [...at.keys()].filter((m) => m < k).at(-1) ?? [...at.keys()][0];
      const hy = Math.max(at.get(near) ?? 0, below + GAP);
      put(k, left - l.w, hy);
      below = hy + l.h;
    });
    return this.p.json();
  }
}

/** The frame's start: MainLoop -> ClearColor (a dark blue-black, not pure black) -> Sequence, as a part of its own
 *  (a transparent MainLoop for keys, no ClearColor); returns the sequence (out "trigger 0..") */
function start(L: Lesson, opts: { transparent?: boolean; clear?: [number, number, number]; part?: [string, string]; explain?: boolean } = {}): string {
  const [title, text] = opts.part ?? (!opts.explain ? [opts.transparent ? "Every frame (a key)" : "Every frame", ""] : opts.transparent
    ? ["Every frame (a key)", `MainLoop with Transparent on runs everything below it every frame; what the patch draws is laid over the program, keyed by its alpha.
       Sequence splits the trigger: trigger 0 first, then 1 ...`]
    : ["Every frame", `MainLoop runs everything below it every frame. ClearColor clears the frame;
       Sequence splits the trigger: trigger 0 first, then 1 ...`]);
  L.part(title, text);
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

// hex, NEOS, SAND, vec3 (the brand colours): in tools/tutorial-looks/look.ts, the audio looks use them too

/** GLSL shared by the brand shaders: hash, value noise, rounded-diamond and rounded-box distances */
const SHAPES_GLSL = `
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float vnoise(vec2 p)
{
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
// distance to a box of half size b with corners rounded by r (negative inside)
float roundBox(vec2 p, vec2 b, float r) { vec2 q = abs(p) - b + r; return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r; }
// sandstorm's rounded diamond: a rounded square turned by 45 degrees, "s" from the centre to a corner
float diamond(vec2 p, float s, float r) { p = mat2(0.7071, -0.7071, 0.7071, 0.7071) * p; return roundBox(p, vec2(s * 0.7071), r); }
`;

// ---- 05: hits as sandstorm diamonds ----

const HITS_FRAG = "IN vec2 texCoord;\n" + `UNI float env; // hidden
UNI float hx; // hidden
UNI float hy; // hidden
UNI float aspect; // hidden
UNI float time; // hidden
UNI vec3 colA; // color
UNI vec3 colB; // color
UNI vec3 dots; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + `
void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0) * 2.25;     // scene units, like a Transform's posX / posY
    vec2 h = vec2(hx, hy);
    float grow = 1.0 - env;                            // 0 on the beat, 1 when it has faded
    // the background: sandstorm's pattern of small rounded diamonds, lit up around the hit for a moment
    vec2 g = p * 9.0;
    vec2 cell = floor(g) + 0.5;
    float dd = diamond(g - cell, 0.32, 0.12);
    float near = exp(-length(p - h) * 2.2) * env;
    float pattern = (1.0 - smoothstep(0.0, 0.04, dd)) * (0.05 + 0.5 * near);
    vec3 col = bg + dots * pattern;
    // the hit: a rounded diamond frame in two colours, offset like the sandstorm badges, growing while it fades
    vec2 q = p - h;
    float s = 0.18 + 0.32 * grow;
    float w = 0.035 * (1.0 - 0.5 * grow);
    vec2 off = vec2(0.03, -0.03) * (1.0 + grow);
    float a = 1.0 - smoothstep(0.0, 0.008, abs(diamond(q + off, s, s * 0.35)) - w);
    float b = 1.0 - smoothstep(0.0, 0.008, abs(diamond(q - off, s, s * 0.35)) - w);
    // each colour on its own half, so the two frames overlap like on the website
    float side = step(0.0, q.y - q.x);
    col = mix(col, colA, a * side * env);
    col = mix(col, colB, b * (1.0 - side) * env);
    outColor = vec4(col, 1.0);
}`;

// ---- 06: the level as a neos mosaic ----

const MOSAIC_LEVEL_FRAG = "IN vec2 texCoord;\n" + `UNI float level; // hidden
UNI float aspect; // hidden
UNI float time; // hidden
UNI float tiles; // range 4 24
UNI vec3 navy; // color
UNI vec3 blue; // color
UNI vec3 lit; // color
UNI vec3 accent; // color
` + SHAPES_GLSL + `
void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = tc * vec2(aspect, 1.0) * tiles;
    vec2 cell = floor(p);
    float n = hash(cell);
    // the calm mosaic: navy at the edges, royal blue in the middle, every tile its own shade, slowly breathing
    vec2 c = (cell + 0.5) / tiles - vec2(aspect * 0.5, 0.5);
    float r = length(c * vec2(1.0 / aspect, 1.0) * 1.6);
    vec3 base = mix(blue * 0.55, navy * 0.6, smoothstep(0.0, 1.0, r));
    base *= 0.85 + 0.3 * n + 0.08 * sin(time * 0.4 + n * 6.28);
    // the level lights the tiles from the middle outwards; the ragged edge comes from each tile's own offset
    float reach = level * 1.15 - r + (n - 0.5) * 0.18;
    float on = smoothstep(0.0, 0.08, reach);
    vec3 col = mix(base, lit * (0.6 + 0.4 * n), on);
    // a few tiles at the edge of the light turn into the accent colour, like the cards on neos.io
    col = mix(col, accent, step(0.93, n) * smoothstep(0.0, 0.05, reach) * (1.0 - smoothstep(0.08, 0.25, reach)));
    // a hairline between the tiles
    vec2 f = fract(p);
    float edge = step(0.03, f.x) * step(0.03, f.y);
    outColor = vec4(col * (0.75 + 0.25 * edge), 1.0);
}`;

// ---- 12: the logo bug as a shape with a pixel staircase ----

const BUG_FRAG = "IN vec2 texCoord;\n" + `UNI sampler2D logo;
UNI float logoAspect; // hidden
UNI float aspect; // hidden
UNI float scale; // hidden
UNI float appear; // hidden
UNI float fade; // hidden
UNI float size; // range 0.08 0.3
UNI vec3 col; // color
UNI vec3 accent; // color
UNI float shadow; // range 0 1

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    // the logo's box: its right edge and top edge at the safe area (3.5 % in), scaled from that corner
    float w = size * scale;
    float h = w * aspect / logoAspect;
    vec2 corner = vec2(0.965, 0.94);
    vec2 uv = (tc - (corner - vec2(w, h))) / vec2(w, h);
    float inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);
    float a = texture(logo, clamp(uv, 0.0, 1.0)).a * inside;
    // a soft dark shadow around it (a small mip level = a blurred logo, free): readable over a bright program
    vec2 c = clamp(uv, 0.0, 1.0);
    float halo = textureLod(logo, c, 4.5).a * exp(-length((uv - c) * vec2(w, h) * vec2(aspect, 1.0)) * 40.0);
    // three pixel squares stepping down left of the logo, like the corners on neos.io; they pop in one after the other
    float px = h * 0.24;                                // their size, in frame heights
    float stair = 0.0;
    for (int k = 0; k < 3; k++)
    {
        vec2 at = vec2(corner.x - w - px / aspect * (1.4 + float(k)), corner.y - px * (1.0 + float(k)));
        vec2 d = (tc - at) * vec2(aspect, 1.0);
        float on = step(float(k) * 0.25 + 0.25, appear);
        stair = max(stair, on * step(0.0, d.x) * step(d.x, px) * step(0.0, d.y) * step(d.y, px));
    }
    vec3 rgb = mix(col, accent, stair * (1.0 - a));
    float alpha = max(max(a, stair), halo * shadow * 0.6);
    rgb = mix(vec3(0.0), rgb, max(a, stair) / max(alpha, 0.001));
    outColor = vec4(rgb, alpha * fade);
}`;

// ---- 15c: sandstorm dunes: the logo's wavy layers as a slow background ----

const DUNES_FRAG = "IN vec2 texCoord;\n" + `UNI float time; // hidden
UNI float aspect; // hidden
UNI float level; // hidden
UNI float bands; // range 3 12
UNI float speed; // range 0 1
UNI float tilt; // range -0.5 0.5
UNI vec3 sand; // color
UNI vec3 coral; // color
UNI vec3 petrol; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + `
// the middle line of band k at x: one big swell all bands share (they lie on each other, like the layers of the
// logo), and a small wave and noise of its own, so no two bands are quite alike
float wave(float x, float k, float t)
{
    return 0.1 * sin(x * 2.1 + t) + 0.012 * sin(x * 4.7 + k * 1.9 - t * 1.3) + (vnoise(vec2(x * 1.2 + t * 0.15, k * 3.1)) - 0.5) * 0.02;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float t = time * speed;
    float y = p.y + p.x * tilt;                          // tilted like the layers in the sandstorm logo
    float gap = 0.95 / bands;
    float hw = gap * 0.34;
    float aa = fwidth(y) * 1.5;
    // the background: a dark warm-to-petrol diagonal, lighter in the middle
    vec3 col = mix(bg, bg * 1.8 + petrol * 0.05, 1.0 - smoothstep(0.0, 0.9, length(p)));
    for (int i = 0; i < 12; i++)
    {
        float k = float(i);
        if (k >= bands) break;
        float mid = -0.475 + (k + 0.5) * gap + wave(p.x, k, t) * (1.0 + level * 0.8);
        float d = y - mid;
        // a soft shadow under each band: the layers lie on top of each other
        col *= 1.0 - 0.55 * smoothstep(-hw - gap * 0.35, -hw, d) * (1.0 - step(-hw, d));
        float inside = 1.0 - smoothstep(hw - aa, hw + aa, abs(d));
        // lit from above: the top edge brightest, like the wooden letters on the wall
        float light = 0.62 + 0.38 * smoothstep(-hw, hw, d) + 0.25 * level;
        vec3 c = mix(sand, coral, smoothstep(0.0, 1.0, k / max(bands - 1.0, 1.0)) * 0.55);
        c = mix(c, petrol, smoothstep(0.1, 0.9, tc.x) * 0.25);
        col = mix(col, c * light, inside);
    }
    // vignette and grain (grain hides banding on big dark screens)
    col *= 1.0 - 0.45 * smoothstep(0.35, 0.95, length(p * vec2(0.8, 1.1)));
    col += (hash(tc * 913.0 + fract(time) * 37.0) - 0.5) * 0.025;
    outColor = vec4(col, 1.0);
}`;

// ---- 1 basics --------------------------------------------------------------------------------------------------

function firstShape(): Lesson {
  const L = new Lesson();
  const seq = start(L, { part: ["1 · The main loop", `
    MainLoop fires its "trigger" every frame (50 times a second in the switcher).
    Everything linked below it runs each frame, top to bottom.
    ClearColor paints the frame first: a very dark blue, not pure black (see lesson 09).
    Sequence splits one trigger into several, run in order: trigger 0 first, then 1 ...`] });
  L.part("2 · A variable = a control", `
    VarSetNumber holds a value under a name, VarGetNumber reads it anywhere in the patch.
    The switcher shows every patch variable in its SEL strip: change "size" there while the patch runs.`);
  const size = L.number("size", 1, [0.2, 3]);
  L.part("3 · Draw something", `
    Transform -> Material -> Mesh: where, in which colour, what.
    The frame is 2.25 units high (y from -1.125 to 1.125); x goes as far as the format is wide (±2 at 16:9, ±3.4 on a 3:1 LED wall).
    rotZ is in degrees. Set colours on the material explicitly: BasicMaterial picks random ones otherwise.
    Transforms NEST: whatever is triggered below a Transform (even below its mesh) moves with it. Shapes that are
    side by side therefore each hang off the Sequence, not off each other.`);
  const a = shape(L, [seq, "trigger 0"], CIRCLE, { radius: 0.45, segments: 64 }, [0.15, 0.55, 1], { posX: -0.8 });
  L.at(1, 0);
  const b = shape(L, [seq, "trigger 1"], RECT, { width: 0.7, height: 0.7 }, [1, 0.35, 0.5], { posX: 0.8, rotZ: 45 });
  L.link(size, "Value", a.t, "scale").link(size, "Value", b.t, "scale");
  return L;
}

function time(): Lesson {
  const L = new Lesson();
  L.intro("Time = speed in Hz", `
    A frequency says how often something repeats per second: 0.1 Hz = once every 10 s, 2 Hz = twice a second.
    SLOW (backgrounds, long talks): 0.01 - 0.2 Hz. Nobody should notice it moving, only that it is alive.
    FAST (accents, music): 1 - 4 Hz, or locked to the music's tempo: bpm / 60 Hz.`);
  const seq = start(L, { explain: true });
  L.part("Slow: an LFO breathing", `
    LFO = low frequency oscillator: a number that swings back and forth by itself, forever.
    Frequency: swings per second. Range Min / Max: where it turns. Waveform: the shape of the swing
    (sine smooth, triangle even, ramp a sawtooth, square jumps, random / smooth random wanders). Phase shifts it in time.
    Here: 0.1 Hz scales the big circle between 0.7 and 1.05: one breath every 10 s.`);
  const slow = L.op("Ops.Anim.LFO_v4", { Frequency: 0.1, "Range Min": 0.7, "Range Max": 1.05 });
  const a = shape(L, [seq, "trigger 0"], CIRCLE, { radius: 0.55, segments: 96 }, [0.2, 0.25, 0.75], { posX: -1.1 });
  L.link(slow, "Result", a.t, "scale");
  L.part("Fast: bouncing", "A triangle LFO at 2 Hz moves the small dot up and down twice a second.");
  const fast = L.op("Ops.Anim.LFO_v4", { Frequency: 2, Waveform: "triangle", "Range Min": -0.45, "Range Max": 0.45 });
  const b = shape(L, [seq, "trigger 1"], CIRCLE, { radius: 0.12, segments: 48 }, [1, 0.55, 0.2], { posX: 0.4 });
  L.link(fast, "Result", b.t, "posY");
  L.part("Steady: a timer", "Timer_v2 counts seconds; times 36 = degrees: one turn every 10 s. A timer never jumps back, an LFO swings.");
  const timer = L.op("Ops.Anim.Timer_v2");
  const deg = L.op("Ops.Math.Multiply", { number2: 36 });
  const c = shape(L, [seq, "trigger 2"], RECT, { width: 0.5, height: 0.5 }, [0.9, 0.9, 1, 0.9], { posX: 1.3 });
  L.link(timer, "Time", deg, "number1").link(deg, "result", c.t, "rotZ");
  L.part("Debugging: VizGraph", `
    VizGraph draws its numbers over time, right here in the editor (not on the output): the slow sine and the fast triangle.
    Link any number into it to see what it really does. Zoom in on the patch if the graph is small. It costs nothing on the show machine.`);
  const graph = L.op("Ops.Ui.VizGraph");
  L.link(slow, "Result", graph, "Number 1").link(fast, "Result", graph, "Number 2");
  return L;
}

function textureStack(): Lesson {
  const L = new Lesson();
  L.intro("Textures are layers", `
    ImageCompose is a canvas in GPU memory: each effect linked below it paints a layer onto it, with a blend mode, like in Photoshop.
    Its "texture_out" is the result; FullscreenRectangle draws it over the whole frame.
    Most backgrounds are this: a gradient, some noise, a colour pass.`);
  const seq = start(L);
  L.part("The layers: gradient, noise, tiles", `
    Layer 1 · Gradient: radial, royal blue in the middle, navy, almost black at the edges (the neos.io colours).
    Layer 2 · Noise: SimplexNoise multiplied over it (blend mode multiply, amount 0.55): darker patches drifting with time x 0.15.
    WHY THIS ORDER: layers paint top to bottom onto what is already there. Multiply brings no colour, it only darkens what is below.
    So the gradient (the colour) must come first; the noise then breaks it up. Swapped, the noise darkens an empty black canvas.
    Layer 3 · Pixelate: the picture so far in big tiles (16 x 9), mixed in at 60 %: the mosaic of neos.io. Amount 1 = only tiles, 0 = none.`);
  const ic = L.op(COMPOSE);
  const grad = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "Radial", Pos: 0.45, Width: 1.2, r: NEOS.blue[0], g: NEOS.blue[1], b: NEOS.blue[2], r2: NEOS.navy[0] * 0.6, g2: NEOS.navy[1] * 0.6, b2: NEOS.navy[2] * 0.6, r3: 0.01, g3: 0.01, b3: 0.03 });
  const noise = L.op("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", { scale: 3, Harmonics: "3", Amount: 0.55, "Blend Mode": "multiply" });
  const tiles = L.op("Ops.Gl.ImageCompose.Pixelate_v2", { "Blend Mode": "normal", Amount: 0.6, width: 16, height: 9 });
  L.link(ic, "Next", grad, "Render").link(grad, "Next", noise, "render").link(noise, "trigger", tiles, "render");
  L.at(1, 1);
  const timer = L.op("Ops.Anim.Timer_v2");
  const slow = L.op("Ops.Math.Multiply", { number2: 0.15 });
  L.link(timer, "Time", slow, "number1").link(slow, "result", noise, "time");
  L.part("Final composition", "Sequence trigger 0 renders the texture, trigger 1 draws it full screen.");
  const full = L.op(FULL);
  L.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", full, "render").link(ic, "texture_out", full, "Texture");
  L.part("Debugging: VizTexture", `
    VizTexture shows a texture inside the editor, right on the op: link any texture port into it to see that step alone.
    Set the noise's Amount to 0 and watch it: the gradient alone. Zoom in on the patch if the picture is small.
    It shows only in the editor, nothing on the output; it costs nothing on the show machine.`);
  const viz = L.op("Ops.Ui.VizTexture");
  L.link(ic, "texture_out", viz, "Texture In");
  return L;
}

// ---- 2 dynamics ------------------------------------------------------------------------------------------------

function slowBackground(): Lesson {
  const L = new Lesson();
  L.intro("SLOW: a background for a whole talk", `
    Rules: nothing catches the eye; changes take 20 - 60 s; the brightest part stays dark (the speaker is the light).
    Two noise layers at different speeds and scales feel organic; one alone looks mechanical.
    Grain hides banding: 8-bit gradients show steps on large dark screens and projectors.
    The vignette darkens the edges, where projector light spills onto the stage.`);
  const seq = start(L);
  L.part("speed", `
    The SEL control: 0.03 = the noise field drifts by its own size in about a minute.
    Timer x speed moves the big noise; x 1.7 more the small one.`);
  const speed = L.number("speed", 0.03, [0, 0.2]);
  const timer = L.op("Ops.Anim.Timer_v2");
  const t1 = L.op("Ops.Math.Multiply");
  const t2 = L.op("Ops.Math.Multiply", { number2: 1.7 });
  L.link(timer, "Time", t1, "number1").link(speed, "Value", t1, "number2").link(t1, "result", t2, "number1");
  L.part("The layers", `
    Gradient: NeosCon navy, diagonal, in Oklab (smoother colour steps than RGB).
    Big noise, softlight: slow cloudy light and shadow.
    Small noise, screen: a faint second layer, 1.7 x faster: depth.
    Pixelate at 25 %: big soft tiles in the light (the neos.io mosaic), only just visible.
    Grain: 5 % animated grain against banding. You do not see it; you see the missing steps.
    Vignette: darker edges. Aspect 0.5625 = 9 / 16 keeps it round on a 16:9 screen.`);
  const ic = L.op(COMPOSE);
  const grad = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "XY", Pos: 0.5, r: NAVY[0] * 0.5, g: NAVY[1] * 0.5, b: NAVY[2] * 0.6, r2: NAVY[0], g2: NAVY[1], b2: NAVY[2], r3: 0.02, g3: 0.02, b3: 0.05, "color space": "Oklab" });
  const big = L.op("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", { scale: 1.6, Harmonics: "3", Amount: 0.7, "Blend Mode": "softlight" });
  const small = L.op("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", { scale: 4, Harmonics: "2", Amount: 0.12, "Blend Mode": "screen", x: 3.1, y: 7.3 });
  const tiles = L.op("Ops.Gl.ImageCompose.Pixelate_v2", { "Blend Mode": "normal", Amount: 0.25, width: 24, height: 13.5 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.05, Speed: 5, "Blend Mode": "normal" });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.25, Sharp: 0.3, Strength: 0.85, Aspect: 0.5625, "Blend Mode": "normal" });
  L.link(ic, "Next", grad, "Render").link(grad, "Next", big, "render").link(big, "trigger", small, "render").link(small, "trigger", tiles, "render").link(tiles, "trigger", grain, "Render").link(grain, "Next", vig, "Render");
  L.link(t1, "result", big, "time").link(t2, "result", small, "time");
  L.part("Final composition", "Sequence trigger 0 renders the layers into the texture, trigger 1 draws it over the frame.");
  const full = L.op(FULL);
  L.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", full, "render").link(ic, "texture_out", full, "Texture");
  return L;
}

function fastHits(): Lesson {
  const L = new Lesson();
  L.intro("FAST: hits on the beat", `
    A hit is an envelope: it jumps up (attack, instant) and decays (150 - 500 ms). Fast things read as music.
    Here an Interval fires on every beat of "bpm"; each beat picks a random place and restarts the decay.
    SAFETY: never more than 3 full-screen flashes a second (photosensitive epilepsy). Keep flashes small or partial, like these.`);
  const seq = start(L, { clear: SAND.dark as [number, number, number] });
  L.part("The beat", `
    bpm (SEL control) -> 60000 / bpm = milliseconds per beat (500 ms at 120 bpm): Interval's period.
    On every beat two random numbers: where the hit lands.`);
  const bpm = L.number("bpm", 120, [60, 180]);
  const ms = L.op("Ops.Math.Divide", { number1: 60000 });
  const beat = L.op("Ops.Trigger.Interval");
  L.link(bpm, "Value", ms, "number2").link(ms, "result", beat, "interval");
  const rx = L.op("Ops.Math.TriggerRandomNumber_v2", { min: -1.6, max: 1.6 });
  const ry = L.op("Ops.Math.TriggerRandomNumber_v2", { min: -0.8, max: 0.8 });
  L.link(beat, "trigger", rx, "Generate").link(rx, "next", ry, "Generate");
  L.part("The envelope and the badge", `
    SimpleAnim_v2 runs 1 -> 0 in 0.35 s each time it is reset (on the beat): size and opacity of the hit.
    One Transform puts the hit in place and grows it while it fades: the eye reads one hit, not a blink.
    Under it a Sequence draws three shapes: a Circle with 4 segments is a diamond. Two outlines a little apart, coral and petrol, and a sand dot: the sandstorm.de badges.`);
  const env = L.op("Ops.Anim.SimpleAnim_v2", { start: 1, end: 0, duration: 0.35, "Wait for Reset": false });
  L.link(seq, "trigger 0", env, "exe").link(ry, "next", env, "reset");
  const place = L.op("Ops.Graphics.Transform");
  L.link(env, "Next", place, "render").link(rx, "result", place, "posX").link(ry, "result", place, "posY");
  const grow = L.op("Ops.Math.MapRange", { "old min": 1, "old max": 0, "new min": 0.6, "new max": 1.6 });
  L.link(env, "result", grow, "value").link(grow, "result", place, "scale");
  const parts = L.seq([place, "trigger"]);
  const a = shape(L, [parts, "trigger 0"], CIRCLE, { radius: 0.3, innerRadius: 0.82, segments: 4 }, SAND.coral, { posX: -0.025, posY: 0.025 });
  L.at(1, 4);
  const b = shape(L, [parts, "trigger 1"], CIRCLE, { radius: 0.3, innerRadius: 0.82, segments: 4 }, SAND.petrol.map((v) => v * 1.4), { posX: 0.025, posY: -0.025 });
  L.at(2, 4);
  const dot = shape(L, [parts, "trigger 2"], CIRCLE, { radius: 0.05, segments: 4 }, SAND.sand);
  for (const m of [a.m, b.m, dot.m]) L.link(env, "result", m, "a");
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
  L.intro("How loud is it?", `
    AudioInput_v3 is the machine's audio input (the switcher's default input device); AudioAnalyzer_v2 measures it every frame.
    Average Volume is the loudness (the mean of the spectrum, 0 = silence; RMS Volume looks right but never drops below 0.5 in cables). Raw it jitters: Smooth with a fast rise and a slow fall is what our eyes expect from light.`);
  const seq = start(L, { clear: [0.02, 0.02, 0.06] });
  L.part("The level: gain and Smooth", `
    gain: the SEL control: how much the level counts. Set it at the sound check, with the real PA, not in the office.
    Smooth: it follows a rise almost at once (1.5) and falls back slowly (12). Higher factor = slower. Careful: in cables the two names are swapped: Dec factor sets the rise, Inc factor the fall.
    VizNumber shows the level in the editor; MapRange turns it into a size.`);
  const an = audio(L, [seq, "trigger 0"], { "FFT size": 1024, Smoothing: 0.5 });
  const gain = L.number("gain", 4, [0, 20]);
  const amp = L.op("Ops.Math.Multiply");
  L.link(an, "Average Volume", amp, "number1").link(gain, "Value", amp, "number2");
  const smooth = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 12, "Dec factor": 1.5 });
  L.link(an, "Trigger Out", smooth, "Update").link(amp, "result", smooth, "Value");
  L.at(1, 5);
  const size = L.op("Ops.Math.MapRange", { "old min": 0, "old max": 1, "new min": 0.35, "new max": 1.4 });
  L.link(smooth, "Result", size, "value");
  const viz = L.op("Ops.Ui.VizNumber");
  L.link(smooth, "Result", viz, "Number");
  L.part("Draw", "A soft blue halo, a cyan core and a thin yellow diamond (the neos.io colours), all scaled by the level: silence = small and calm (a good state for pauses).");
  const both = L.seq([smooth, "Next"]);
  const glow = shape(L, [both, "trigger 0"], CIRCLE, { radius: 0.6, segments: 96 }, [0.1, 0.2, 1, 0.3]);
  L.at(1, 1);
  const core = shape(L, [both, "trigger 1"], CIRCLE, { radius: 0.32, segments: 96 }, NEOS.cyan);
  L.at(2, 1);
  const frame = shape(L, [both, "trigger 2"], CIRCLE, { radius: 0.8, innerRadius: 0.97, segments: 4 }, NEOS.yellow);
  L.link(size, "result", glow.t, "scale").link(size, "result", core.t, "scale").link(size, "result", frame.t, "scale");
  return L;
}

function bassAndBeat(): Lesson {
  const L = new Lesson();
  L.intro("Bass, highs and the beat", `
    The FFT Array splits the sound into bands: index 0 is the lowest. At FFT size 1024 (48 kHz) each index is 47 Hz wide:
    index 2 = ~100 Hz (kick drum, bass), index 200 = ~9 kHz (hi-hats).
    A beat is the bass jumping above its own recent average. Comparing with the average (not a fixed level) works for quiet and loud songs alike.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("bass / average", "The level at ~100 Hz (0..1), and the same smoothed over about a second.");
  const an = audio(L, [seq, "trigger 0"], { "FFT size": 1024, Smoothing: 0.3 });
  const bassRaw = L.op("Ops.Array.ArrayGetNumber", { index: 2 });
  const bass = L.op("Ops.Math.Divide", { number2: 255 });
  L.link(an, "FFT Array", bassRaw, "array").link(bassRaw, "value", bass, "number1");
  const avg = L.op("Ops.Anim.Smooth", { "Inc factor": 30 });
  L.link(an, "Trigger Out", avg, "Update").link(bass, "result", avg, "Value");
  L.part("beat", "bass > average + threshold, and TriggerChangedTrue fires once when that becomes true. threshold is an SEL control: lower = more beats.");
  const threshold = L.number("threshold", 0.12, [0, 0.5]);
  const above = L.op("Ops.Math.Sum");
  const isBeat = L.op("Ops.Math.Compare.GreaterThan");
  const onBeat = L.op("Ops.Boolean.TriggerChangedTrue");
  L.link(avg, "Result", above, "number1").link(threshold, "Value", above, "number2");
  L.link(bass, "result", isBeat, "number1").link(above, "result", isBeat, "number2").link(isBeat, "result", onBeat, "Value");
  L.part("Flash on the beat", "A full-frame violet wash at 18 % that decays in 0.4 s: a pulse, not a strobe.");
  const env = L.op("Ops.Anim.SimpleAnim_v2", { start: 1, end: 0, duration: 0.4, "Wait for Reset": false });
  L.link(avg, "Next", env, "exe").link(onBeat, "Next", env, "reset");
  const layers = L.seq([env, "Next"]);
  const wash = shape(L, [layers, "trigger 0"], RECT, { width: 8, height: 3 }, [0.35, 0.2, 0.9]);
  L.at(1, 1);
  const dim = L.op("Ops.Math.Multiply", { number2: 0.18 });
  L.link(env, "result", dim, "number1").link(dim, "result", wash.m, "a");
  L.part("Bass ring, hi-hat dot", "The ring breathes with the bass (fast rise, slower fall); the dot in the middle flickers with the highs.");
  const bsm = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 6, "Dec factor": 1 });
  L.link(layers, "trigger 1", bsm, "Update").link(bass, "result", bsm, "Value");
  const radius = L.op("Ops.Math.MapRange", { "new min": 0.5, "new max": 1.5 });
  L.link(bsm, "Result", radius, "value");
  const ring = shape(L, [bsm, "Next"], CIRCLE, { radius: 0.5, innerRadius: 0.92, segments: 128 }, [0.85, 0.85, 1]);
  L.link(radius, "result", ring.t, "scale");
  L.at(1, 0);
  const hiRaw = L.op("Ops.Array.ArrayGetNumber", { index: 200 });
  const hi = L.op("Ops.Math.MapRange", { "old min": 0, "old max": 160, "new min": 0, "new max": 0.12 });
  L.link(an, "FFT Array", hiRaw, "array").link(hiRaw, "value", hi, "value");
  const spark = shape(L, [layers, "trigger 2"], CIRCLE, { radius: 1, segments: 24 }, [1, 1, 1]);
  L.link(hi, "result", spark.t, "scale");
  return L;
}

const SPECTRUM_FRAG = "IN vec2 texCoord;\n" + `UNI sampler2D fft;
UNI float bars; // range 8 96
UNI float gain; // range 0 4
UNI float mirror; // range 0 1
UNI float idle; // range 0 0.3
UNI float time; // hidden
UNI vec3 colLow; // color
UNI vec3 colMid; // color
UNI vec3 colHigh; // color
UNI vec3 bg; // color

float level(float bar)
{
    // the FFT values are 0 .. 255 (a float texture): scaled here, per pixel, instead of in an array op on the CPU
    float v = clamp(texture(fft, vec2(pow(bar, 1.6) * 0.5 + 0.002, 0.5)).r / 255.0 * gain, 0.0, 1.0);
    // silence is not black: a low shimmer keeps the screen alive in pauses
    return max(v, idle * (0.6 + 0.4 * sin(time * 1.3 + bar * 17.0)));
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    float x = tc.x;
    if (mirror > 0.5) x = abs(x * 2.0 - 1.0);
    float bar = floor(x * bars) / bars;
    float v = level(bar);
    // the floor line at 30 % of the height: bars above, their reflection below
    float floorY = 0.3;
    bool reflected = tc.y < floorY;
    float y = reflected ? (floorY - tc.y) * 1.6 : (tc.y - floorY) / (1.0 - floorY - 0.08);
    // each bar is a stack of segments, like an LED meter: lit up to the level
    float segs = 28.0;
    float seg = floor(y * segs) / segs;
    float inBar = step(0.18, fract(x * bars)) * step(fract(x * bars), 0.92);
    float inSeg = step(0.22, fract(y * segs));
    float on = step(seg, v) * inBar * inSeg;
    // colour by height: low, mid, high
    vec3 c = seg < 0.5 ? mix(colLow, colMid, seg * 2.0) : mix(colMid, colHigh, seg * 2.0 - 1.0);
    // background: a dark navy gradient, brighter towards the floor, and a soft glow above loud bars
    vec3 col = bg * (0.6 + 0.6 * exp(-abs(tc.y - floorY) * 6.0));
    col += c * 0.18 * v * exp(-max(0.0, y - v) * 6.0) * inBar * (reflected ? 0.0 : 1.0);
    col = mix(col, c, on * (reflected ? 0.22 * (1.0 - y) : 1.0));
    col += vec3(0.6, 0.8, 1.0) * 0.25 * exp(-abs(tc.y - floorY) * 400.0);  // the floor line
    outColor = vec4(col, 1.0);
}`;

function spectrumShader(): Lesson {
  const L = new Lesson();
  L.intro("Your own shader, with controls", `
    ArrayToTexture_v2 turns the FFT array into a texture (one row); a CustomShader_v2 reads it. The whole picture is one GPU pass:
    every pixel runs the shader at once, the CPU only uploads 512 numbers.
    The shader's uniforms become ports and, unlinked, SEL controls in the switcher. Comments on their lines set the control:
    // range 8 128 (a slider), // color (a colour picker), // hidden (no control).
    "idle" keeps a low shimmer in silence: a black screen during a pause looks broken.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("Raw values to the GPU", "The FFT array (0 .. 255) goes into the texture as it is (a float texture); the shader scales it. Every array op in between would loop over all values on the CPU each frame.");
  const an = audio(L, [seq, "trigger 0"], { "FFT size": 1024, Smoothing: 0.7 });
  const tex = L.op("Ops.Gl.ArrayToTexture_v2", { "Source Structure": "MONO", Size: "Row", Filter: "linear" });
  L.link(an, "FFT Array", tex, "array").link(an, "Trigger Out", tex, "Update");
  L.part("The shader", `
    Open it (Fragment Code): bars, gain, mirror, idle and the colours are its uniforms. Edit the code in the editor; the switcher reloads on save.
    Each bar is a stack of LED segments, coloured by height (low, mid, high); below the floor line its reflection, faint. A soft glow over loud bars.`);
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": SPECTRUM_FRAG, bars: 48, gain: 1.6, mirror: 1, idle: 0.08, ...vec3("colLow", [0.15, 0.25, 1]), ...vec3("colMid", NEOS.cyan), ...vec3("colHigh", NEOS.yellow), ...vec3("bg", NEOS.navy.map((v) => v * 0.5)) });
  const full = L.op(FULL);
  L.link(tex, "Next", sh, "render").link(sh, "trigger", full, "render").link(tex, "Texture out", sh, "fft").link(timer, "Time", sh, "time");
  return L;
}

// ---- 4 rooms & walls -------------------------------------------------------------------------------------------

function darkRoom(): Lesson {
  const L = new Lesson();
  L.intro("Dark rooms: light is precious", `
    In a dark hall the screen is the brightest thing. Big bright areas blind the audience and wash out the stage.
    Budget: most of the frame dark, the light in thin lines and small shapes; let them glow instead of making them big.
    Glow = the picture blurred, added on top of itself (blend mode add). Thin + glow looks bright but stays dark.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("1 · Thin lines", "Five lines, 0.012 units thick (~6 px at 1080p), slowly turning, drawn into a texture (RenderToTexture_v3) on opaque black: on a transparent texture the blurred glow would turn transparent too and vanish when added. Each line hangs off the Sequence (transforms nest).");
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { filter: "linear" });
  const black = L.op("Ops.Gl.ClearColor", { r: 0, g: 0, b: 0, a: 1 });
  const lines = L.seq([black, "trigger"]);
  L.link(seq, "trigger 0", rtt, "render").link(rtt, "trigger", black, "render");
  const timer = L.op("Ops.Anim.Timer_v2");
  const rot = L.op("Ops.Math.Multiply", { number2: 4 });
  L.link(timer, "Time", rot, "number1");
  for (let k = 0; k < 5; k++) {
    L.at(k + 1, 0);
    const s = shape(L, [lines, `trigger ${k}`], RECT, { width: 5, height: 0.012 }, [0.55 + 0.1 * k, 0.5, 1], { posY: -0.5 + k * 0.25 });
    const off = L.op("Ops.Math.Sum", { number2: k * 9 - 18 });
    L.link(rot, "result", off, "number1").link(off, "result", s.t, "rotZ");
  }
  L.part("2 · Glow", "A copy of the lines at a quarter of the size (480 x 270), blurred (amount 6 there = 24 at full size) and made 3 x brighter (RgbMath c*x): the halo. A blur costs pixels x radius: at quarter size it is 1/16 of the pixels and 1/4 of the radius, ~60 x cheaper, and a halo has no detail to lose.");
  const small = L.op(COMPOSE, { Size: "Manual", Width: 480, Height: 270 });
  const blur = L.op("Ops.Gl.ImageCompose.Blur", { amount: 6 });
  const boost = L.op("Ops.Gl.ImageCompose.Math.RgbMath", { Operation: "c*x", r: 3, g: 3, b: 3 });
  L.link(rtt, "texture", small, "Base Texture").link(small, "Next", blur, "render").link(blur, "trigger", boost, "Render");
  L.part("3 · Sharp + glow, vignette", "The sharp lines with the glow added on top (blend mode add): a bright core in a soft halo. Then the edges black: no light spills on the stage's edges.");
  const ic = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: "add" });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.1, Sharp: 0.5, Strength: 1, Aspect: 0.5625 });
  L.link(rtt, "texture", ic, "Base Texture").link(ic, "Next", add, "render").link(add, "trigger", vig, "Render").link(small, "texture_out", add, "Image");
  L.part("Final composition", "The Sequence runs it in order: lines into their texture (trigger 0), the glow (1), sharp + glow (2), then draws the result over the frame (3).");
  const full = L.op(FULL);
  L.link(seq, "trigger 1", small, "Render").link(seq, "trigger 2", ic, "Render").link(seq, "trigger 3", full, "render").link(ic, "texture_out", full, "Texture");
  return L;
}

function ledWall(): Lesson {
  const L = new Lesson();
  L.intro("LED walls: every pixel counts", `
    The NeosCon wall: 3 panels of 256 x 256 = 768 x 256 pixels. Fine detail turns into noise there, and cameras film moire on thin lines.
    Render small on purpose: this ImageCompose is 96 x 32 (one LED block = 8 x 8 pixels), drawn up with filter "nearest": crisp blocks.
    LEDs are very bright and their black is real black: use saturated colours, keep the maximum at 60 - 80 %, leave black space.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("Pattern", "A saturated gradient (cyan, magenta, orange at 75 - 80 %), noise multiplied over it, black stripes cut gaps: bold shapes, slowly sliding, half the wall dark.");
  const ic = L.op(COMPOSE, { Size: "Manual", Width: 96, Height: 32, Filter: "nearest" });
  const grad = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "X", r: 0, g: 0.55, b: 0.75, r2: 0.75, g2: 0.05, b2: 0.45, r3: 0.8, g3: 0.35, b3: 0 });
  const noise = L.op("Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", { scale: 2.5, Harmonics: "2", "Blend Mode": "multiply" });
  const stripes = L.op("Ops.Gl.ImageCompose.Stripes_v4", { Num: 9, Width: 0.45, Rotate: 0.12, r: 0, g: 0, b: 0, Amount: 1, "Blend Mode": "normal" });
  L.at(1, 1);
  const timer = L.op("Ops.Anim.Timer_v2");
  const t = L.op("Ops.Math.Multiply", { number2: 0.25 });
  L.link(timer, "Time", t, "number1");
  L.link(ic, "Next", grad, "Render").link(grad, "Next", noise, "render").link(noise, "trigger", stripes, "Render").link(t, "result", noise, "time").link(t, "result", stripes, "Offset");
  L.part("panels", "SEL control: 1 shows the three panels' borders in green. Check the mapping on the real wall before the show.");
  const panels = L.number("panels", 0, [0, 1]);
  const grid = L.op("Ops.Gl.ImageCompose.GridTexture_v2", { "Cells X": 3, "Cells Y": 1, "Line thickness X": 0.03, "Line thickness Y": 0.06, "Line red": 0, "Line green": 1, "Line Blue": 0 });
  L.link(stripes, "trigger", grid, "render").link(panels, "Value", grid, "Amount");
  L.part("Final composition", "FullscreenRectangle with Scale Fit: on a 768 x 256 wall the 96 x 32 texture fills it exactly (3:1 both); on a 16:9 screen it shows as a band, a preview of the wall.");
  const full = L.op(FULL, { Scale: "Fit" });
  L.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", full, "render").link(ic, "texture_out", full, "Texture");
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
  L.intro("A lower third (Bauchbinde) as a key", `
    MainLoop with Transparent on: what the patch draws is laid over the program, keyed by its alpha. Name the folder lt-... or key-... and it shows on the KEY rows.
    IN: keyframes on the timeline. The switcher restarts the patch each time it goes on air, so the timeline plays from 0 every time.
    OUT: the patch sets outSeconds (0.6) and reads onAir; when it goes off air the switcher sets onAir to 0 and waits 0.6 s for the patch to animate out.
    TEXT: the variables name and role are text fields in SEL: type the speaker's name during the show.`);
  const seq = start(L, { transparent: true });
  L.part("Out", "outSeconds = 0.6 tells the switcher how long the out animation takes. BoolAnim: 1 while on air, 1 -> 0 in 0.6 s (cubic in) once onAir becomes 0. Everything below is multiplied by it.");
  const out = outAnimation(L, [seq, "trigger 0"], 0.6);
  L.part("In: keyframes", `
    Three Number ops whose "value" is animated (the editor's timeline, keyframe icon on the port):
    bar 0 -> 1 in 0.5 s (expo out), name from 0.25 s, role from 0.5 s: a staggered entrance reads calmer than all at once.`);
  const barIn = L.op("Ops.Number.Number");
  const nameIn = L.op("Ops.Number.Number");
  const roleIn = L.op("Ops.Number.Number");
  L.animate(barIn, "value", [[0, 0], [0.5, 1, EASE.expoOut]]);
  L.animate(nameIn, "value", [[0, 0], [0.25, 0], [0.75, 1, EASE.cubicOut]]);
  L.animate(roleIn, "value", [[0, 0], [0.5, 0], [0.95, 1, EASE.cubicOut]]);
  L.part("Bar", "A navy bar growing from the left (pivot left), an orange accent edge. Its width is in x out x 1.9.");
  const parts = L.seq([out, "trigger"]);
  const bar = shape(L, [parts, "trigger 0"], RECT, { width: 0, height: 0.32, "pivot x": "left", "pivot y": "bottom" }, [NAVY[0], NAVY[1], NAVY[2], 0.92], { posX: -1.8, posY: -0.95 });
  L.at(1, 1);
  const barW = L.product([barIn, "result"], [out, "value"], 1.9);
  L.link(barW, "result", bar.mesh, "width");
  L.at(2, 1);
  const accent = shape(L, [parts, "trigger 1"], RECT, { width: 0.025, height: 0.32, "pivot x": "left", "pivot y": "bottom" }, [1, 0.42, 0.33], { posX: -1.8, posY: -0.95 });
  L.link(out, "value", accent.m, "a");
  L.part("Texts", `
    TextTexture_v6 renders the variable into a texture (Draw Mesh off) when its Render is triggered: link it into the frame's trigger chain, or it stays empty.
    Text is drawn on the CPU and uploaded, but only when the text changes: animate its rectangle (position, width, alpha), which costs the GPU nothing, never the text itself.
    A rectangle as wide as the text's aspect x its height shows it, pivot left.
    Each slides in from the left (MapRange of its keyframe value) and fades with in x out. FontFile loads the font.`);
  L.op("Ops.Html.FontFile_v2", { file: "SourceCodePro-Bold.otf", family: "SourceCodePro" });
  const text = (variable: string, value: string, y: number, h: number, rgb: number[], inOp: string, after: [string, string], col: number) => {
    L.at(col, 1);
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
  text("name", "Ada Lovelace", -0.8, 0.15, [1, 1, 1], nameIn, [parts, "trigger 2"], 0);
  text("role", "Analytical Engines", -0.93, 0.1, LILAC, roleIn, [parts, "trigger 3"], 1);
  return L;
}

function logoBug(): Lesson {
  const L = new Lesson();
  L.files.push([LOGO, "logo.png"]);
  L.intro("A logo bug (corner logo)", `
    Texture_v3 loads logo.png; in the switcher its File is an image control: pick another image from this folder or the show's images/ folder, or upload one from the iPad.
    IN: a keyframed scale with "back out" easing (overshoots, then settles). WHILE ON: a very slow LFO, 1.5 % breathing.
    OUT: as in the lower third (outSeconds 0.4).
    The look: no plate. The logo's shape in one light colour, a soft shadow, three pixel squares stepping down beside it (the corners of neos.io).`);
  const seq = start(L, { transparent: true });
  L.part("Out", "outSeconds 0.4; BoolAnim runs 1 -> 0 when onAir becomes 0 (lesson 11).");
  const out = outAnimation(L, [seq, "trigger 0"], 0.4);
  L.part("Scale", "keyframes (0 -> 1 in 0.7 s, back out: a pop) x LFO (0.05 Hz, 0.985 - 1.015: breathing) x out.");
  const pop = L.op("Ops.Number.Number");
  L.animate(pop, "value", [[0, 0], [0.7, 1, EASE.backOut]]);
  const breathe = L.op("Ops.Anim.LFO_v4", { Frequency: 0.05, "Range Min": 0.985, "Range Max": 1.015 });
  const scale = L.product([pop, "result"], [breathe, "Result"], [out, "value"]);
  L.part("Logo and shader", `
    The shader uses only the logo's alpha (its shape) and paints it in "col": any logo, also a dark one, works on a dark program.
    The shadow is the logo blurred (a small mipmap level, free on the GPU): readable over a bright program too.
    Three pixel squares in "accent" pop in one after the other as the logo appears ("appear" = the pop keyframes).
    size, col, accent and shadow are SEL controls; scale and fade come from the animations.`);
  const tex = L.op("Ops.Gl.Texture_v3", { File: "logo.png", Filter: "mipmap", Wrap: "clamp to edge" });
  const info = L.op("Ops.Gl.CanvasInfo");
  L.at(1, 0);
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": BUG_FRAG, size: 0.16, shadow: 0.7, ...vec3("col", [0.96, 0.96, 1]), ...vec3("accent", NEOS.cyan) });
  const full = L.op(FULL);
  L.link(out, "trigger", sh, "render").link(sh, "trigger", full, "render");
  L.link(tex, "Texture", sh, "logo").link(tex, "Aspect Ratio", sh, "logoAspect").link(info, "Aspect Ratio", sh, "aspect");
  L.link(scale, "result", sh, "scale").link(pop, "result", sh, "appear").link(out, "value", sh, "fade");
  return L;
}

// ---- 6 GPU, not CPU --------------------------------------------------------------------------------------------

/** the dot field all three versions draw: "count" dots at random places, the field slowly turning */
function field(L: Lesson, title: string, text: string) {
  L.intro(title, text);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("count, turning", "count: SEL control, how many dots. Raise it in the switcher and watch the cost on this patch's button (CPU ms, GPU ms per frame). Timer x 3 = degrees: the field turns 3° a second.");
  const count = L.number("count", 2000, [100, 20000]);
  L.at(1, 0);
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
  L.part("Per dot, per frame", "The positions: an array, computed once. Then index -> x = array[3 i], y = array[3 i + 1] -> Transform -> Circle. Everything below Repeat runs count times a frame.");
  const pos = positions(L, count);
  const turning = L.op("Ops.Graphics.Transform");
  const mat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: DOT_RGB[0], g: DOT_RGB[1], b: DOT_RGB[2], a: 1 });
  L.link(seq, "trigger 0", turning, "render").link(turning, "trigger", mat, "render").link(turn, "result", turning, "rotZ");
  const rep = L.op("Ops.Trigger.Repeat_v2", { Repeats: 2000 });
  L.link(mat, "trigger", rep, "Execute").link(count, "Value", rep, "Repeats");
  L.at(1, 3);
  const ix = L.op("Ops.Math.Multiply", { number2: 3 });
  const iy = L.op("Ops.Math.Sum", { number2: 1 });
  const gx = L.op("Ops.Array.ArrayGetNumber");
  const gy = L.op("Ops.Array.ArrayGetNumber");
  L.link(rep, "index", ix, "number1").link(ix, "result", iy, "number1");
  L.link(pos, "Array Out", gx, "array").link(ix, "result", gx, "index").link(pos, "Array Out", gy, "array").link(iy, "result", gy, "index");
  L.at(0, 7);
  const t = L.op("Ops.Graphics.Transform");
  const dot = L.op(CIRCLE, DOT);
  L.link(rep, "Next", t, "render").link(t, "trigger", dot, "render").link(gx, "value", t, "posX").link(gy, "value", t, "posY");
  return L;
}

function manyInstanced(): Lesson {
  const L = new Lesson();
  const { seq, count, turn } = field(L, "13b · Many things, instanced", `
    The same field with MeshInstancer_v4: the positions array goes to the GPU, the circle's geometry once, and ONE draw call draws every copy.
    The CPU does the same work for 20 dots as for 20000. The array is computed once and again only when "count" changes;
    keep it that way: an array op that changes every frame loops over all its values on the CPU and uploads them again.
    Moving the whole field (the Transform above) is free. Moving every dot differently: do it in a shader (13c), or with a shader effect on the instancer.`);
  L.part("One draw call", "Circle with Draw off only provides its geometry; MeshInstancer_v4 draws it at every position of the array.");
  const all = shape(L, [seq, "trigger 0"], CIRCLE, { ...DOT, Draw: false }, DOT_RGB);
  L.link(turn, "result", all.t, "rotZ");
  const inst = L.op("Ops.Gl.MeshInstancer_v4");
  L.at(1, 2);
  const pos = positions(L, count);
  L.link(all.mesh, "trigger", inst, "exe").link(all.mesh, "geometry", inst, "geom").link(pos, "Array Out", inst, "positions");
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
  L.part("The shader", "Open Fragment Code: a grid of cells, a random point per cell (a hash), the distance to it = inside the dot or not. fwidth(p.y) = one pixel: the edge is smoothed over it.");
  const info = L.op("Ops.Gl.CanvasInfo");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": FIELD_FRAG, count: 2000, twinkle: 0.5, "dotColor X": DOT_RGB[0], "dotColor Y": DOT_RGB[1], "dotColor Z": DOT_RGB[2] });
  const full = L.op(FULL);
  L.link(seq, "trigger 0", sh, "render").link(sh, "trigger", full, "render");
  L.link(count, "Value", sh, "count").link(timer, "Time", sh, "time").link(info, "Aspect Ratio", sh, "aspect");
  return L;
}

// ---- 7 playing with logos ---------------------------------------------------------------------------------------

/** GLSL shared by the logo shaders: noise, and the logo's place in the frame */
const LOGO_GLSL = `
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float vnoise(vec2 p)
{
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
// where a frame position (0..1) lies on the logo (0..1 inside): the logo centred at pos, as wide as size x the frame
vec2 logoUV(vec2 tc, vec2 pos, float size, float aspect, float logoAspect)
{
    float w = size * aspect;
    return (tc - pos) * vec2(aspect, 1.0) / vec2(w, w / logoAspect) + 0.5;
}
// the logo's alpha = its shape (its colours are not used)
float logoAlpha(sampler2D t, vec2 uv)
{
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return 0.0;
    return texture(t, uv).a;
}
// how much of an area "texels" logo pixels wide the logo covers: a mipmap level holds exactly that (made at upload)
float logoCover(sampler2D t, vec2 uv, float texels)
{
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return 0.0;
    return textureLod(t, uv, max(0.0, log2(texels))).a;
}
`;

/** Texture_v3 for a logo (mipmapped, clamped): an image control in SEL; returns the op (out "Texture", "Aspect Ratio") */
function logoTexture(L: Lesson, file: string, name: string): string {
  L.files.push([file, name]);
  return L.op("Ops.Gl.Texture_v3", { File: name, Filter: "mipmap", Wrap: "clamp to edge" });
}

const LOGO_LILAC = [0.78, 0.76, 1];
const LOGO_ORANGE = [1, 0.5, 0.36];

const DOTS_FRAG = "IN vec2 texCoord;\n" + `UNI sampler2D logoA;
UNI sampler2D logoB;
UNI float aspectA; // hidden
UNI float aspectB; // hidden
UNI float aspect; // hidden
UNI float time; // hidden
UNI float bass; // hidden
UNI float dots; // range 30 160
UNI float size; // range 0.2 0.9
UNI float hold; // range 3 30
UNI float scatter; // range 0 3
UNI float twinkle; // range 0 1
UNI vec3 colA; // color
UNI vec3 colB; // color
` + LOGO_GLSL + `
void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y); // y up
    // a grid of dots, "dots" rows high; each dot a little off its cell's centre
    vec2 p = tc * vec2(aspect, 1.0) * dots;
    vec2 cell = floor(p);
    vec2 jitter = 0.5 + 0.2 * (vec2(hash(cell), hash(cell + 31.0)) - 0.5);
    vec2 home = (cell + jitter) / dots / vec2(aspect, 1.0);
    // which logo: each for "hold" seconds, then 1.5 s of flowing over to the other
    float t = mod(time, 2.0 * hold);
    float which = smoothstep(hold - 1.5, hold, t) * (1.0 - smoothstep(2.0 * hold - 1.5, 2.0 * hold, t));
    float changing = 1.0 - abs(which * 2.0 - 1.0);
    // every dot asks "is the logo here?" through a noise field: wide at the start (the logo condenses out of the
    // noise in 3 s), wider while the logos change and on every bass hit, nearly still otherwise
    float flow = (1.0 - smoothstep(0.0, 3.0, time)) * 1.2 + changing * 0.25 + scatter * bass * 0.12 + 0.004;
    vec2 off = (vec2(vnoise(home * 4.0 + time * 0.3), vnoise(home * 4.0 + 17.0 - time * 0.3)) - 0.5) * flow;
    vec2 q = home + off;
    // each dot asks how much of its own area the logo covers (a mip level as big as one dot), so thin lines survive
    float texA = float(textureSize(logoA, 0).x) / (size * aspect * dots);
    float texB = float(textureSize(logoB, 0).x) / (size * aspect * dots);
    float a = mix(logoCover(logoA, logoUV(q, vec2(0.5), size, aspect, aspectA), texA),
                  logoCover(logoB, logoUV(q, vec2(0.5), size, aspect, aspectB), texB), which);
    float lit = smoothstep(0.12, 0.35, a);
    // logo dots big and coloured across the frame, the others a faint dust
    float r = min(0.4, mix(0.12, 0.36, lit) * (1.0 + bass * scatter * 0.3));
    float aa = fwidth(p.y);
    float on = 1.0 - smoothstep(r - aa, r + aa, length(fract(p) - jitter));
    float tw = 1.0 - twinkle * 0.25 * (1.0 + sin(time * 2.0 + hash(cell + 7.0) * 6.2832));
    vec3 col = mix(colA * 0.25, mix(colA, colB, smoothstep(0.25, 0.75, tc.x)), lit);
    // a soft glow around the logo's dots, and a deep navy behind everything: depth instead of flat black
    float glow = lit * (1.0 - smoothstep(0.0, 0.5, length(fract(p) - jitter))) * 0.35;
    vec3 back = mix(vec3(0.01, 0.01, 0.025), vec3(0.07, 0.05, 0.17), 1.0 - smoothstep(0.0, 0.8, length((tc - 0.5) * vec2(aspect, 1.0))));
    outColor = vec4(back + col * (on + glow) * tw, 1.0);
}`;

function logoDots(): Lesson {
  const L = new Lesson();
  L.intro("14a · A logo from dots", `
    Thousands of dots on a grid; each asks the logo "am I inside you?" and lights up if so: the logo is made of dots.
    They read the logo through a moving noise field: wide open at the start (the logo condenses out of the noise in 3 s),
    opening while NeosCon flows over into Sandstorm (every "hold" seconds) and on every bass hit ("scatter").
    Each dot reads the logo at a mipmap level as big as itself (how much of the dot the logo covers), so thin letters survive.
    All in one shader: 8 000 or 30 000 dots cost the same (lesson 13). The CPU sets time, the bass level and the controls.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("Bass", "The level around 100 Hz (lesson 07), fast up, slow down: one number a frame to the shader.");
  const an = audio(L, [seq, "trigger 0"], { "FFT size": 1024, Smoothing: 0.3 });
  const raw = L.op("Ops.Array.ArrayGetNumber", { index: 2 });
  const norm = L.op("Ops.Math.Multiply", { number2: 1 / 255 });
  const bass = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 8, "Dec factor": 1 });
  L.link(an, "FFT Array", raw, "array").link(raw, "value", norm, "number1").link(an, "Trigger Out", bass, "Update").link(norm, "result", bass, "Value");
  L.part("Two logos", "Their alpha is all the shader uses: the shape. Colours come from colA / colB (SEL), so any logo works on the dark: pick other images in SEL.");
  const a = logoTexture(L, LOGO, "neoscon.png");
  const b = logoTexture(L, SANDSTORM, "sandstorm.png");
  L.at(1, 0);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  L.part("The shader", "Open Fragment Code: the grid, the noise field (flow), the two logos mixed by which, big coloured dots inside, dust outside.");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": DOTS_FRAG, dots: 90, size: 0.62, hold: 8, scatter: 1, twinkle: 0.5,
    "colA X": LOGO_LILAC[0], "colA Y": LOGO_LILAC[1], "colA Z": LOGO_LILAC[2], "colB X": LOGO_ORANGE[0], "colB Y": LOGO_ORANGE[1], "colB Z": LOGO_ORANGE[2] });
  const full = L.op(FULL);
  L.link(seq, "trigger 1", sh, "render").link(sh, "trigger", full, "render");
  L.link(a, "Texture", sh, "logoA").link(b, "Texture", sh, "logoB").link(a, "Aspect Ratio", sh, "aspectA").link(b, "Aspect Ratio", sh, "aspectB");
  L.link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time").link(bass, "Result", sh, "bass");
  return L;
}

const LIGHT_FRAG = "IN vec2 texCoord;\n" + `UNI sampler2D logo;
UNI float logoAspect; // hidden
UNI float aspect; // hidden
UNI float time; // hidden
UNI float size; // range 0.2 0.9
UNI float posX; // range 0 1
UNI float posY; // range 0 1
UNI float shine; // range 0 1.5
UNI float every; // range 2 20
UNI float glow; // range 0 1
UNI vec3 colA; // color
UNI vec3 colB; // color
` + LOGO_GLSL + `
void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y); // y up
    vec2 uv = logoUV(tc, vec2(posX, posY), size, aspect, logoAspect);
    float a = logoAlpha(logo, uv);
    // the glow: a small mipmap level of the logo, read back up = a blurred logo, computed once at upload: free
    vec2 c = clamp(uv, 0.0, 1.0);
    float halo = textureLod(logo, c, 5.5).a * exp(-length(uv - c) * 6.0);
    // inside: the two colours in a slow wave across the logo, bent by noise
    float n = vnoise(uv * vec2(2.0, 0.8) + vec2(time * 0.05, 0.0));
    vec3 fill = mix(colA, colB, 0.5 + 0.5 * sin(uv.x * 4.0 - time * 0.4 + n * 3.0)) * 0.8;
    // a shine sweeping across in 1.2 s, every "every" seconds
    float sweep = mod(time, every) / 1.2 * 1.8 - 0.4;
    float band = exp(-pow((uv.x + (uv.y - 0.5) * 0.4 - sweep) * 7.0, 2.0));
    vec3 col = fill + band * shine;
    outColor = vec4(mix(colA * halo * glow * 0.5, col, a), 1.0);
}`;

function logoLight(): Lesson {
  const L = new Lesson();
  L.intro("14b · Light inside the logo", `
    The logo as a window: two colours in slow noise move inside its shape, a shine sweeps across every few seconds,
    a soft glow around it. Calm enough to hold for a whole break, on the big screen and on an LED wall.
    The glow is free: the logo texture has mipmaps (smaller and smaller copies, made once at upload); reading a small
    one back at full size is a blurred logo, without a blur pass. pos is an XY pad in SEL.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The logo", "Texture_v3 with Filter mipmap (the glow reads a small mip level): an image control in SEL. CanvasInfo gives the frame's aspect, the timer the time.");
  const logo = logoTexture(L, SANDSTORM, "sandstorm.png");
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  L.part("The shader", "uv = where this pixel lies on the logo; a = inside or not; fill, sweep (band) and halo; one pass.");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": LIGHT_FRAG, size: 0.6, posX: 0.5, posY: 0.5, shine: 0.8, every: 6, glow: 0.6,
    "colA X": LOGO_LILAC[0], "colA Y": LOGO_LILAC[1], "colA Z": LOGO_LILAC[2], "colB X": LOGO_ORANGE[0], "colB Y": LOGO_ORANGE[1], "colB Z": LOGO_ORANGE[2] });
  const full = L.op(FULL);
  L.link(seq, "trigger 0", sh, "render").link(sh, "trigger", full, "render");
  L.link(logo, "Texture", sh, "logo").link(logo, "Aspect Ratio", sh, "logoAspect").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

const DISSOLVE_FRAG = "IN vec2 texCoord;\n" + `UNI sampler2D logo;
UNI float logoAspect; // hidden
UNI float aspect; // hidden
UNI float progress; // hidden
UNI float size; // range 0.1 0.9
UNI float posX; // range 0 1
UNI float posY; // range 0 1
UNI float grain; // range 3 60
UNI vec3 col; // color
UNI vec3 edgeCol; // color
` + LOGO_GLSL + `
void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y); // y up
    vec2 uv = logoUV(tc, vec2(posX, posY), size, aspect, logoAspect);
    float a = logoAlpha(logo, uv);
    // every point of the logo has a noise value; it appears once the front (progress) has passed it
    vec2 g = uv * vec2(grain, grain / logoAspect);
    // two noises summed bunch up around 0.5: spread them over 0..1 again, so the dissolve runs evenly
    float n = smoothstep(0.25, 0.75, vnoise(g) * 0.7 + vnoise(g * 3.1 + 5.0) * 0.3);
    float front = progress * 1.3 - 0.15;
    float shown = smoothstep(n - 0.015, n + 0.015, front);
    // a glowing edge at the front, only while it moves
    float edge = (1.0 - smoothstep(0.0, 0.1, abs(front - n))) * smoothstep(0.0, 0.05, progress) * (1.0 - smoothstep(0.92, 1.0, progress));
    outColor = vec4(mix(col, edgeCol * 1.6, edge), a * max(shown, edge));
}`;

function logoDissolve(): Lesson {
  const L = new Lesson();
  L.intro("14c · Dissolve in and out (a key)", `
    The logo appears through noise with a glowing edge and leaves the same way. A key: transparent, restart on take.
    progress (0 = nothing, 1 = all) = the keyframes in (0 -> 1 in 1.4 s) x the out animation (onAir, 1 s).
    Every point of the logo has a noise value and shows once progress has passed it: the dissolve. grain = the noise's size.`);
  const seq = start(L, { transparent: true });
  L.part("progress: in x out", "Keyframes 0 -> 1 in 1.4 s (cubic out) times the out animation (outSeconds 1): one number drives both directions.");
  const out = outAnimation(L, [seq, "trigger 0"], 1);
  L.at(1, 0);
  const inn = L.op("Ops.Number.Number");
  L.animate(inn, "value", [[0, 0], [1.4, 1, EASE.cubicOut]]);
  const progress = L.op("Ops.Math.Multiply");
  L.link(inn, "result", progress, "number1").link(out, "value", progress, "number2");
  L.part("The shader", "a = the logo's shape; n = noise; shown where progress has passed n; edge = close to the front. The logo is an image control in SEL.");
  const logo = logoTexture(L, SANDSTORM, "sandstorm.png");
  const info = L.op("Ops.Gl.CanvasInfo");
  L.at(1, 0);
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": DISSOLVE_FRAG, size: 0.5, posX: 0.5, posY: 0.5, grain: 14,
    "col X": 1, "col Y": 1, "col Z": 1, "edgeCol X": LOGO_ORANGE[0], "edgeCol Y": LOGO_ORANGE[1], "edgeCol Z": LOGO_ORANGE[2] });
  const full = L.op(FULL);
  L.link(out, "trigger", sh, "render").link(sh, "trigger", full, "render");
  L.link(logo, "Texture", sh, "logo").link(logo, "Aspect Ratio", sh, "logoAspect").link(info, "Aspect Ratio", sh, "aspect").link(progress, "result", sh, "progress");
  return L;
}

const MORPH_FRAG = "IN vec2 texCoord;\n" + `UNI sampler2D logoA;
UNI sampler2D logoB;
UNI float aspectA; // hidden
UNI float aspectB; // hidden
UNI float aspect; // hidden
UNI float time; // hidden
UNI float fade; // hidden
UNI float size; // range 0.05 0.6
UNI float posX; // range 0 1
UNI float posY; // range 0 1
UNI float hold; // range 2 30
UNI float style; // range 0 2
UNI vec3 col; // color
` + LOGO_GLSL + `
void main()
{
    // A for "hold" seconds, 0.8 s change, B for "hold" seconds, change back
    float t = mod(time, 2.0 * hold);
    float which = smoothstep(hold - 0.8, hold, t) * (1.0 - smoothstep(2.0 * hold - 0.8, 2.0 * hold, t));
    float changing = 1.0 - abs(which * 2.0 - 1.0);
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y); // y up
    float a;
    if (style < 0.5)
    {
        // 0 dissolve: each point swaps when "which" passes its noise value
        float n = vnoise(tc * vec2(aspect, 1.0) * 60.0);
        float aA = logoAlpha(logoA, logoUV(tc, vec2(posX, posY), size, aspect, aspectA));
        float aB = logoAlpha(logoB, logoUV(tc, vec2(posX, posY), size, aspect, aspectB));
        a = mix(aA, aB, smoothstep(n - 0.05, n + 0.05, which));
    }
    else
    {
        if (style < 1.5)
        {
            // 1 pixelate: big blocks in the middle of the change, the swap hidden in them
            float block = max(0.0005, changing * 0.03);
            vec2 b = vec2(block / aspect, block);
            tc = (floor(tc / b) + 0.5) * b;
        }
        else
        {
            // 2 glitch: rows torn sideways during the change
            float row = floor(tc.y * 60.0);
            tc.x += (hash(vec2(row, floor(time * 24.0))) - 0.5) * 0.2 * changing * step(0.6, hash(vec2(row, 3.0)));
        }
        float aA = logoAlpha(logoA, logoUV(tc, vec2(posX, posY), size, aspect, aspectA));
        float aB = logoAlpha(logoB, logoUV(tc, vec2(posX, posY), size, aspect, aspectB));
        a = mix(aA, aB, step(0.5, which));
    }
    outColor = vec4(col, a * fade);
}`;

function logoMorph(): Lesson {
  const L = new Lesson();
  L.intro("14d · Sponsor loop (a key)", `
    Two logos take turns in the corner: "hold" seconds each, then a 0.8 s change. style picks the change:
    0 dissolve (noise), 1 pixelate (the swap hides in big blocks), 2 glitch (rows torn sideways).
    A key: fades in and out with onAir (0.5 s). pos is an XY pad, size the logo's width in the frame.`);
  const seq = start(L, { transparent: true });
  L.part("fade: in x out", "Keyframes 0 -> 1 in 0.5 s times the out animation (outSeconds 0.5). (Named fade: out is a reserved word in GLSL.)");
  const out = outAnimation(L, [seq, "trigger 0"], 0.5);
  L.at(1, 0);
  const inn = L.op("Ops.Number.Number");
  L.animate(inn, "value", [[0, 0], [0.5, 1, EASE.cubicOut]]);
  const fade = L.op("Ops.Math.Multiply");
  L.link(inn, "result", fade, "number1").link(out, "value", fade, "number2");
  L.part("The shader", "which = A or B by time; style 0 mixes per point through noise, 1 and 2 bend the lookup (blocks, torn rows) and swap in the middle. Both logos are image controls in SEL.");
  const a = logoTexture(L, LOGO, "neoscon.png");
  const b = logoTexture(L, SANDSTORM, "sandstorm.png");
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  L.at(1, 0);
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": MORPH_FRAG, size: 0.2, posX: 0.85, posY: 0.88, hold: 8, style: 0, "col X": 1, "col Y": 1, "col Z": 1 });
  const full = L.op(FULL);
  L.link(out, "trigger", sh, "render").link(sh, "trigger", full, "render");
  L.link(a, "Texture", sh, "logoA").link(b, "Texture", sh, "logoB").link(a, "Aspect Ratio", sh, "aspectA").link(b, "Aspect Ratio", sh, "aspectB");
  L.link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time").link(fade, "result", sh, "fade");
  return L;
}

// ---- 8 brand looks ----------------------------------------------------------------------------------------------

/** The level of the audio input, smoothed (lesson 06) and scaled by a SEL control "gain"; returns the Smooth op (out "Result", trigger "Next") */
function loudness(L: Lesson, seq: string): string {
  const an = audio(L, [seq, "trigger 0"], { "FFT size": 1024, Smoothing: 0.5 });
  const gain = L.number("gain", 4, [0, 20]);
  const amp = L.op("Ops.Math.Multiply");
  L.link(an, "Average Volume", amp, "number1").link(gain, "Value", amp, "number2");
  const smooth = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 12, "Dec factor": 1.5 });
  L.link(an, "Trigger Out", smooth, "Update").link(amp, "result", smooth, "Value");
  return smooth;
}

function neosMosaic(): Lesson {
  const L = new Lesson();
  L.intro("15a · neos.io: a mosaic that listens", `
    The neos.io look: navy to royal blue, big square tiles in slightly different shades, cyan and yellow as accents.
    One shader draws all tiles; the level of the room lights them from the middle outwards, every tile with its own small offset, so the edge is ragged.
    Silence: a calm, slowly breathing mosaic. Loud: cyan light spreading out, a few yellow tiles at its edge.`);
  const seq = start(L, { clear: [0.02, 0.02, 0.06] });
  L.part("The level", "Audio level as in lesson 06: gain (SEL) x Average Volume, Smooth: fast up, slow down.");
  const level = loudness(L, seq);
  L.part("The shader", `
    Open Fragment Code: tiles = how many rows; navy, blue = the calm mosaic; lit, accent = the light. All SEL controls.
    hash(cell) gives every tile its own random number: its shade, its breathing, its offset in the light.`);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": MOSAIC_LEVEL_FRAG, tiles: 9, ...vec3("navy", NEOS.navy), ...vec3("blue", NEOS.blue), ...vec3("lit", NEOS.cyan), ...vec3("accent", NEOS.yellow) });
  const full = L.op(FULL);
  L.link(level, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(level, "Result", sh, "level").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

function sandstormHits(): Lesson {
  const L = new Lesson();
  L.intro("15b · sandstorm.de: hits as badges", `
    The sandstorm look on dark: sand, coral and petrol; rounded diamonds; a pattern of small diamonds; two outlines a little apart, each in its own colour.
    The beat of lesson 05, drawn by one shader: on every beat a badge pops up at a random place, grows while it fades and lights the diamond pattern around it.`);
  const seq = start(L, { clear: SAND.dark as [number, number, number] });
  L.part("The beat", "As in lesson 05: bpm (SEL) -> Interval; on every beat a random place and the envelope restarts (1 -> 0 in 0.5 s).");
  const bpm = L.number("bpm", 120, [60, 180]);
  const ms = L.op("Ops.Math.Divide", { number1: 60000 });
  const beat = L.op("Ops.Trigger.Interval");
  L.link(bpm, "Value", ms, "number2").link(ms, "result", beat, "interval");
  const rx = L.op("Ops.Math.TriggerRandomNumber_v2", { min: -1.4, max: 1.4 });
  const ry = L.op("Ops.Math.TriggerRandomNumber_v2", { min: -0.7, max: 0.7 });
  L.link(beat, "trigger", rx, "Generate").link(rx, "next", ry, "Generate");
  const env = L.op("Ops.Anim.SimpleAnim_v2", { start: 1, end: 0, duration: 0.5, "Wait for Reset": false });
  L.link(seq, "trigger 0", env, "exe").link(ry, "next", env, "reset");
  L.part("The shader", `
    Open Fragment Code: diamond() is the rounded diamond (a rounded square turned 45 degrees); the pattern repeats it in a grid.
    env, hx, hy come from the beat; colA, colB, dots, bg are SEL colours.`);
  const info = L.op("Ops.Gl.CanvasInfo");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": HITS_FRAG, ...vec3("colA", SAND.coral), ...vec3("colB", SAND.petrol.map((v) => v * 1.4)), ...vec3("dots", SAND.sand), ...vec3("bg", SAND.dark) });
  const full = L.op(FULL);
  L.link(env, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(env, "result", sh, "env").link(rx, "result", sh, "hx").link(ry, "result", sh, "hy").link(info, "Aspect Ratio", sh, "aspect");
  return L;
}

function sandstormDunes(): Lesson {
  const L = new Lesson();
  L.intro("15c · sandstorm.de: dunes", `
    The wavy layers of the sandstorm logo as a slow background: bands in sand and coral, lit from above, each with a soft shadow on the one below.
    SLOW rules (lesson 04): speed 0.25 = a wave takes about 25 s to pass; the level of the room lifts the waves a little, never fast.
    Grain and a vignette keep the dark parts smooth on big screens.`);
  const seq = start(L, { clear: SAND.dark as [number, number, number] });
  L.part("The level", "Audio level as in lesson 06; here it only makes the waves a little higher.");
  const level = loudness(L, seq);
  L.part("The shader", `
    Open Fragment Code: wave() is each band's middle line (two slow sines and noise); bands, speed, tilt and the colours are SEL controls.
    Try tilt 0 for flat dunes, bands 10 for fine sand.`);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": DUNES_FRAG, bands: 6, speed: 0.25, tilt: 0.18, ...vec3("sand", SAND.sand), ...vec3("coral", SAND.coral), ...vec3("petrol", SAND.petrol), ...vec3("bg", SAND.dark) });
  const full = L.op(FULL);
  L.link(level, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(level, "Result", sh, "level").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

// ---- 15d: glowing dot columns (after a Blender loop by Ducky 3D) ----

const COLUMNS_FRAG = "IN vec2 texCoord;\n" + `UNI float time; // hidden
UNI float aspect; // hidden
UNI float level; // hidden
UNI float columns; // range 16 80
UNI float speed; // range 0 1
UNI vec3 hot; // color
UNI vec3 warm; // color
` + SHAPES_GLSL + `
// light as heat: black, a deep warm brown, the warm colour, the hot colour, almost white at the top
vec3 heat(float i)
{
    vec3 c = mix(vec3(0.0), warm * 0.35, smoothstep(0.0, 0.3, i));
    c = mix(c, warm, smoothstep(0.2, 0.6, i));
    c = mix(c, hot, smoothstep(0.5, 0.95, i));
    return c + vec3(1.0, 0.95, 0.85) * 0.35 * smoothstep(0.9, 1.4, i);
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    float t = time * speed;
    // columns across the width; dots along each column, closer than they are wide (they overlap like bokeh)
    float cx = tc.x * columns;
    float ci = floor(cx);
    float fx = fract(cx) - 0.5;
    float cy = tc.y * columns / aspect / 0.6;
    float fy = (fract(cy + hash(vec2(ci, 1.0))) - 0.5) * 0.6;
    // a slow, soft noise field sets the light: dark blobs swim through the glow
    float b = 0.7 * vnoise(vec2(ci * 0.09 + t * 0.6, tc.y * 1.8 - t)) + 0.3 * vnoise(vec2(ci * 0.23 - t * 0.8, tc.y * 3.7 + t * 0.7));
    b = (0.15 + 0.85 * smoothstep(0.1, 0.8, b)) * (0.9 + 0.6 * level);
    float body = exp(-fx * fx * 16.0);                       // the column's own soft light
    float d = length(vec2(fx, fy));
    float disc = smoothstep(0.34, 0.26, d) * (0.75 + 0.25 * smoothstep(0.1, 0.3, d)); // a dot, brighter at its rim
    vec3 col = heat(b * (0.55 * body + 0.85 * disc));
    // vignette and grain
    vec2 p = tc - 0.5;
    col *= 1.0 - 0.5 * smoothstep(0.3, 0.8, length(p * vec2(aspect * 0.6, 1.0)));
    col += (hash(tc * 731.0 + fract(time) * 17.0) - 0.5) * 0.02;
    outColor = vec4(col, 1.0);
}`;

// ---- 15e: a floor of tiles that light up near a moving point (after Blender loops by Ducky 3D) ----

const FLOOR_FRAG = "IN vec2 texCoord;\n" + `UNI float time; // hidden
UNI float aspect; // hidden
UNI float level; // hidden
UNI float tiles; // range 4 30
UNI float speed; // range 0 2
UNI float reach; // range 0.5 6
UNI vec3 base; // color
UNI vec3 lit; // color
UNI vec3 rim; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + `
void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    // a floor seen at an angle: further up the screen = further away (the horizon just above the frame)
    float z = 0.55 / (0.62 - p.y);
    vec2 g = vec2(p.x * z * 1.3, z) * tiles * 0.5 + vec2(0.0, time * speed);
    vec2 cell = floor(g);
    vec2 f = fract(g) - 0.5;
    // the moving point, in floor cells: it wanders left and right ahead of the camera
    vec2 orb = vec2(sin(time * 0.37) * tiles * 0.45, tiles * 0.5 * 0.95 + time * speed + sin(time * 0.23) * 1.5);
    float dist = length(cell + 0.5 - orb);
    float prox = exp(-dist * dist / (reach * reach)) * (0.7 + 0.8 * level);
    // a rounded tile with a bevel: light from the top left, the bevel catches it
    float d = roundBox(f, vec2(0.42), 0.1);
    float aa = fwidth(g.y) * 1.5;
    float inside = 1.0 - smoothstep(-aa, aa, d);
    float edge = smoothstep(-0.09, 0.0, d);
    float facing = dot(normalize(f + 1e-4), vec2(-0.6, 0.8));
    vec3 tile = mix(base, lit, smoothstep(0.0, 1.0, prox)) * (0.8 + 0.3 * hash(cell));
    tile += rim * edge * max(facing, 0.0) * (0.35 + prox);
    tile *= 1.0 - 0.35 * edge * max(-facing, 0.0);
    vec3 col = mix(bg * 0.4, tile, inside);
    // glow around the lit tiles, fading with distance
    col += lit * prox * 0.25;
    col = mix(col, bg, smoothstep(1.2, 3.5, z));
    col *= 1.0 - 0.4 * smoothstep(0.4, 1.0, length(p * vec2(0.7, 1.2)));
    col += (hash(tc * 577.0 + fract(time) * 23.0) - 0.5) * 0.02;
    outColor = vec4(col, 1.0);
}`;

function glowColumns(): Lesson {
  const L = new Lesson();
  L.intro("15d · Glowing columns", `
    After a Blender loop by Ducky 3D, redrawn as one 2D shader: columns of soft dots, a slow noise field moving light and dark through them.
    The colours are a heat scale, black -> brown -> "warm" -> "hot" -> almost white: the sandstorm sand and coral here. The level adds a little light.
    The trick of many 3D looks: one simple shape repeated densely, one hue, soft light and grain. All of it fits in a fragment shader.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06; here it only brightens the glow a little.");
  const level = loudness(L, seq);
  L.part("The shader", `
    Open Fragment Code: columns, speed and the two colours are SEL controls. heat() maps light to colour; disc is a dot, body the column's own glow.
    Try columns 24 for big bokeh dots, or cyan and blue for a neos.io version.`);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": COLUMNS_FRAG, columns: 44, speed: 0.12, ...vec3("hot", SAND.sand), ...vec3("warm", [0.85, 0.32, 0.08]) });
  const full = L.op(FULL);
  L.link(level, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(level, "Result", sh, "level").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

function tileFloor(): Lesson {
  const L = new Lesson();
  L.intro("15e · neos.io: a floor of tiles", `
    After Blender loops by Ducky 3D: a floor of rounded tiles seen at an angle, moving slowly towards you; near a wandering point the tiles light up in cyan.
    2.5D, not 3D: the shader turns the screen position into a place on the floor (further up = further away), then draws a tile there with a lit bevel.
    neos.io colours: navy tiles, cyan light, a blue rim, fog into the dark at the back.`);
  const seq = start(L, { clear: [0.01, 0.01, 0.04] });
  L.part("The level", "Audio level as in lesson 06: the point lights more tiles when the room is loud.");
  const level = loudness(L, seq);
  L.part("The shader", `
    Open Fragment Code: z is the distance on the floor; orb is the wandering point; prox how close a tile is to it (reach = how far its light goes).
    tiles, speed, reach and the four colours are SEL controls.`);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": FLOOR_FRAG, tiles: 12, speed: 0.4, reach: 2.2, ...vec3("base", NEOS.navy.map((v) => v * 0.9)), ...vec3("lit", NEOS.cyan), ...vec3("rim", [0.25, 0.4, 1]), ...vec3("bg", [0.01, 0.01, 0.04]) });
  const full = L.op(FULL);
  L.link(level, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(level, "Result", sh, "level").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

// ---- 9 after Ducky 3D: looks from his Blender loops, each redrawn as one 2D shader -------------------------------

/** a lesson whose whole picture is one CustomShader fed with the room's level, the time and the frame's aspect */
function levelLook(title: string, intro: string, frag: string, values: Record<string, PortValue>, opts: { level: string; shader: string }): Lesson {
  const L = new Lesson();
  L.intro(title, intro);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", opts.level);
  const level = loudness(L, seq);
  L.part("The shader", opts.shader);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": frag, ...values });
  const full = L.op(FULL);
  L.link(level, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(level, "Result", sh, "level").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

/** uniforms every look gets from levelLook */
const LOOK_HEAD = "IN vec2 texCoord;\n" + `UNI float time; // hidden
UNI float aspect; // hidden
UNI float level; // hidden
`;
/** vignette and a little grain: depth, and no banding in dark gradients on big screens (needs SHAPES_GLSL) */
const LOOK_TAIL = `
vec3 finish(vec3 col, vec2 p, float strength)
{
    col *= 1.0 - strength * smoothstep(0.35, 0.95, length(p * vec2(0.75, 1.0)));
    return col + (hash(p * 811.0 + fract(time) * 31.0) - 0.5) * 0.02;
}
`;

const IRIS_FRAG = LOOK_HEAD + `UNI float fibers; // range 200 900
UNI float pupil; // range 0.04 0.3
UNI vec3 inner; // color
UNI vec3 outer; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + LOOK_TAIL + `
// one ring of fibres: n strands around the circle, each with its own brightness and length, waving a little
float strands(vec2 p, float n, float seed, float start, float lift)
{
    float r = length(p);
    float a = atan(p.y, p.x) / 6.2832 + 0.5 + time * 0.004;
    a += (vnoise(vec2(r * 9.0 + seed, time * 0.15 + seed)) - 0.5) * 0.012;   // the strands bend
    float fa = a * n;
    float id = mod(floor(fa), n);
    float line = smoothstep(0.5, 0.1, abs(fract(fa) - 0.5));
    float len = mix(0.18, 0.42, pow(hash(vec2(id, seed)), 1.5)) * lift;
    float along = (r - start) / len;
    return line * hash(vec2(id, seed + 3.0)) * smoothstep(0.0, 0.08, along) * (1.0 - smoothstep(0.35, 1.0, along));
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float r = length(p);
    // the pupil narrows when it gets loud and breathes a little in silence
    float pr = pupil * (1.0 - 0.45 * clamp(level, 0.0, 1.0)) * (1.0 + 0.04 * sin(time * 0.8));
    float lift = 1.0 + 0.35 * level;
    float f = strands(p, fibers, 1.0, pr, lift) + 0.7 * strands(p, floor(fibers * 0.63), 7.0, pr * 1.1, lift * 0.8);
    // colour along the radius: hot at the pupil, the outer colour towards the tips
    float k = smoothstep(pr, pr + 0.3, r);
    vec3 col = mix(inner * 1.4, outer, k) * f * (0.75 + 0.6 * level);
    col += inner * 0.9 * exp(-pow((r - pr) / 0.02, 2.0));                    // the bright rim round the pupil
    col += outer * 0.12 * exp(-r * 4.0);                                      // soft light in the iris
    col = mix(bg, col + bg, smoothstep(pr - 0.006, pr + 0.004, r));           // the pupil is the dark
    outColor = vec4(finish(col, p, 0.6), 1.0);
}`;

const WARP_FRAG = LOOK_HEAD + `UNI float streaks; // range 60 400
UNI float speed; // range 0 3
UNI vec3 core; // color
UNI vec3 tail; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + LOOK_TAIL + `
// one layer of streaks: each angle cell may hold a streak flying outwards; log(r) makes them speed up near the edge
vec3 layer(vec2 p, float n, float seed, float t)
{
    float r = length(p);
    float fa = (atan(p.y, p.x) / 6.2832 + 0.5) * n;
    float id = mod(floor(fa), n);
    float h = hash(vec2(id, seed));
    float d = abs(fract(fa) - 0.5) * 6.2832 * r / n;                 // distance to the streak's line, in frame heights
    float line = smoothstep(0.0006 + 0.003 * r, 0.0, d);
    float u = fract(log(r + 0.02) * 0.9 - t * (0.5 + h) + h * 9.0);   // where the streak is on its way out
    float len = 0.25 + 0.4 * hash(vec2(id, seed + 5.0));
    float body = smoothstep(1.0 - len, 1.0, u) * smoothstep(1.0, 0.985, u); // a bright head, a long tail behind it
    float on = step(0.35, hash(vec2(id, seed + 9.0)));
    return mix(tail, core, pow(body, 3.0)) * body * line * on * smoothstep(0.02, 0.25, r);
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float t = time * speed * (1.0 + 0.8 * level);
    vec3 col = layer(p, streaks, 1.0, t) + 0.7 * layer(p, floor(streaks * 0.61), 4.0, t * 0.8);
    float r = length(p);
    col *= 1.0 + 1.2 * level;
    col += core * 0.5 * exp(-r * 18.0) * (0.6 + level) + tail * 0.12 * exp(-r * 4.0);  // light at the vanishing point
    outColor = vec4(finish(bg + col, p, 0.5), 1.0);
}`;

const CONTOUR_FRAG = LOOK_HEAD + `UNI float lines; // range 8 60
UNI float speed; // range 0 1
UNI float scale; // range 0.5 4
UNI float sparkle; // range 0 1
UNI vec3 low; // color
UNI vec3 high; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + LOOK_TAIL + `
float fbm(vec2 p)
{
    float v = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) { v += a * vnoise(p); p = p * 2.03 + vec2(1.7, 9.2); a *= 0.5; }
    return v;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float t = time * speed;
    // a height field that flows: noise, pushed around by another noise
    vec2 q = p * scale;
    vec2 warp = vec2(fbm(q + vec2(0.0, t)), fbm(q + vec2(5.2, -t * 0.7)));
    float h = fbm(q + warp * 1.4 + t * 0.2);
    // contour lines where h crosses a step; every fifth one brighter, like a map
    float v = h * lines;
    float d = abs(fract(v + 0.5) - 0.5);
    float aa = max(fwidth(v), 1e-4);
    float line = 1.0 - smoothstep(0.0, aa * 1.5, d);
    float glow = exp(-d / aa * 0.35) * (0.25 + 0.35 * level);
    float major = step(4.5, mod(floor(v + 0.5), 5.0));
    float hn = smoothstep(0.32, 0.68, h);
    vec3 c = mix(low, high, hn);
    vec3 col = bg + c * (line * (0.45 + 0.55 * major) + glow) * (0.8 + 0.5 * level) + c * 0.07 * hn * hn;   // + a faint fill: the hills glow a little
    // sparkle: here and there a short piece of line flares up and fades, each spot on its own beat
    vec2 g = p * 26.0;
    vec2 cell = floor(g);
    float ph = hash(cell);
    float tw = pow(max(0.0, sin(time * (0.6 + ph) + ph * 40.0)), 24.0) * step(1.0 - 0.3 * sparkle, hash(cell + 5.0));
    float spot = exp(-dot(fract(g) - 0.5, fract(g) - 0.5) * 14.0);
    col += mix(c, vec3(1.0), 0.6) * tw * spot * exp(-d / aa * 0.5) * 1.6 * (1.0 + level);
    outColor = vec4(finish(col, p, 0.6), 1.0);
}`;

const TUNNEL_FRAG = LOOK_HEAD + `UNI float rings; // range 2 16
UNI float twist; // range 0 3
UNI float speed; // range 0 3
UNI vec3 colA; // color
UNI vec3 colB; // color
UNI vec3 colC; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + LOOK_TAIL + `
void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    // the far end drifts slowly: the tunnel bends
    vec2 c = vec2(sin(time * 0.21), cos(time * 0.17)) * 0.12;
    p -= c * (1.0 - smoothstep(0.0, 0.7, length(p)));
    float r = length(p);
    float z = 0.25 / max(r, 1e-3);                                    // depth: the centre is far away
    float a = atan(p.y, p.x) / 6.2832 + z * twist * 0.1 + time * 0.02;
    float u = z * rings - time * speed * (1.0 + level);
    float id = floor(u);
    float f = fract(u);
    // every ring a round tube with a dark gap, three colours in turn, fine grooves along it, a glossy highlight
    float m = mod(id, 3.0);
    vec3 band = m < 1.0 ? colA : (m < 2.0 ? colB : colC);
    float tube = smoothstep(0.12, 0.3, f) * smoothstep(0.98, 0.8, f);
    float s = sin(clamp((f - 0.12) / 0.86, 0.0, 1.0) * 3.1416);       // 0 at the tube's edges, 1 on its top
    float groove = 0.6 + 0.4 * pow(abs(sin(a * 3.1416 * 120.0 + id * 3.0)), 2.0);
    vec3 col = band * tube * groove * (0.25 + 0.75 * s * s);
    col += vec3(1.0) * 0.35 * pow(s, 24.0) * tube;                     // the highlight along the top of each tube
    col *= exp(-z * 0.45) * 1.2;                                       // far = dark
    col += colB * 0.12 * smoothstep(0.08, 0.0, r) * (0.5 + level);
    outColor = vec4(finish(bg + col, p, 0.8), 1.0);
}`;

const HALFTONE_FRAG = "IN vec2 texCoord;\n" + `UNI sampler2D logo;
UNI float logoAspect; // hidden
UNI float aspect; // hidden
UNI float time; // hidden
UNI float level; // hidden
UNI float rows; // range 30 140
UNI float size; // range 0.2 0.9
UNI float wave; // range 0 1
UNI float split; // range 0 3
UNI vec3 colA; // color
UNI vec3 colB; // color
UNI vec3 bg; // color
` + LOGO_GLSL + `
// one print of dots: each dot as big as the logo is dense under it, a slow wave running through the sizes
float dots(vec2 tc, vec2 shift)
{
    vec2 p = (tc + shift) * vec2(aspect, 1.0) * rows;
    vec2 cell = floor(p);
    vec2 home = (cell + 0.5) / rows / vec2(aspect, 1.0);
    float texels = float(textureSize(logo, 0).x) / (size * aspect * rows);
    float a = logoCover(logo, logoUV(home, vec2(0.5), size, aspect, logoAspect), texels);
    vec2 c = (home - 0.5) * vec2(aspect, 1.0);
    float w = 0.5 + 0.5 * sin(length(c) * 14.0 - time * 1.6 + c.x * 3.0);
    float r = 0.48 * sqrt(a) * (1.0 - wave * 0.55 * w) * (1.0 + 0.25 * level) + 0.06 * (1.0 - a) * w * wave;
    float aa = fwidth(p.y);
    return 1.0 - smoothstep(r - aa, r + aa, length(fract(p) - 0.5));
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    // two prints of the same dots, a little apart, like a misregistered print; louder = further apart
    vec2 o = vec2(0.6 + split * (0.6 + level), 0.3) / rows / vec2(aspect, 1.0) * 0.5;
    vec3 col = min(bg + colA * dots(tc, o) + colB * dots(tc, -o), vec3(1.0));
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    col *= 1.0 - 0.5 * smoothstep(0.4, 1.0, length(p * vec2(0.7, 1.0)));
    outColor = vec4(col, 1.0);
}`;

const BURST_FRAG = "IN vec2 texCoord;\n" + `UNI float env; // hidden
UNI float seed; // hidden
UNI float aspect; // hidden
UNI float time; // hidden
UNI float sparks; // range 40 300
UNI float reach; // range 0.2 1.2
UNI vec3 hot; // color
UNI vec3 cool; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + `
// one ring of sparks: each angle cell holds one spark flying out at its own speed, a streak behind it
float sparksAt(vec2 p, float n, float s, float age)
{
    float r = length(p);
    float fa = (atan(p.y, p.x) / 6.2832 + 0.5) * n + hash(vec2(s, n));
    float id = mod(floor(fa), n);
    float h = hash(vec2(id, s));
    float go = reach * (0.35 + 0.65 * h) * (1.0 - pow(1.0 - age, 3.0));   // fast out, slowing down
    float side = abs(fract(fa) - 0.5) * 6.2832 * r / n;
    float back = go - r;                                               // > 0: behind the spark's head
    float trail = 0.03 + 0.12 * h * (1.0 - age);
    float head = exp(-(side * side + back * back) / 0.00002);
    float tail = step(0.0, back) * (1.0 - smoothstep(0.0, trail, back)) * exp(-side * side / 0.000004);
    return (head * 1.5 + tail * 0.6) * step(0.25, hash(vec2(id, s + 2.0)));
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float age = 1.0 - env;                                             // 0 at the beat, 1 when it has died away
    float fade = env * env;
    float s = sparksAt(p, sparks, seed, age) + sparksAt(p * 1.15, floor(sparks * 0.7), seed + 13.0, age);
    vec3 col = mix(cool, hot, fade) * s * (0.25 + fade);
    col += hot * exp(-length(p) * 14.0) * fade * 1.5;                  // the flash at the centre
    // between beats a slow dust, so the screen is never black
    vec2 g = p * 40.0 + vec2(time * 0.3, 0.0);
    float dust = smoothstep(0.08, 0.0, length(fract(g) - 0.5)) * step(0.85, hash(floor(g)));
    col += cool * dust * 0.25 * (0.6 + 0.4 * sin(time + hash(floor(g)) * 6.0));
    col = bg + col;
    col *= 1.0 - 0.5 * smoothstep(0.4, 1.0, length(p * vec2(0.75, 1.0)));
    col += (hash(tc * 911.0 + fract(time) * 7.0) - 0.5) * 0.02;
    outColor = vec4(col, 1.0);
}`;

function iris(): Lesson {
  return levelLook("16a · Iris", `
    After Ducky 3D's eye animations: thousands of fine fibres round a dark pupil, like an iris seen up close.
    The pupil narrows when the room gets loud and the fibres grow and brighten; in silence it breathes slowly.
    A good calm background for talks: it hardly moves, but it is clearly alive.`, IRIS_FRAG,
    { fibers: 520, pupil: 0.17, ...vec3("inner", NEOS.yellow), ...vec3("outer", SAND.coral), ...vec3("bg", [0.01, 0.008, 0.01]) },
    { level: "Audio level as in lesson 06: it narrows the pupil and lengthens the fibres.",
      shader: `Open Fragment Code: strands() draws one ring of fibres: the angle cut into "fibers" thin cells, each with its own length and brightness.
        Two rings with different counts hide the pattern. Try the neos colours: inner cyan, outer blue.` });
}

function warp(): Lesson {
  return levelLook("16b · Warp", `
    After Ducky 3D's light-speed intros: streaks of light rushing out of a vanishing point, as if flying through stars.
    Each streak lives in one thin slice of the circle; log(r) makes it slow far away and fast near the edge, which reads as depth.
    Loud = faster and brighter. A strong opener or walk-in loop.`, WARP_FRAG,
    { streaks: 220, speed: 0.6, ...vec3("core", [0.85, 0.95, 1]), ...vec3("tail", NEOS.blue.map((v) => v * 1.6)), ...vec3("bg", [0.005, 0.005, 0.02]) },
    { level: "Audio level as in lesson 06: it speeds the flight up and makes the streaks brighter.",
      shader: `Open Fragment Code: layer() is one set of streaks (each angle cell holds a streak or none); two layers with different counts.
        speed and streaks are SEL controls; core is the colour of a streak's head, tail the colour behind it.` });
}

function contours(): Lesson {
  return levelLook("16c · Contour lines", `
    After Ducky 3D's abstract Eevee loops: glowing contour lines of a slowly flowing landscape, like a living map.
    The landscape is noise (fbm: noise at four scales added up); each line is where its height crosses a step. Every fifth line is brighter.
    fwidth() keeps the lines one pixel thin at any size. Very calm: a background for long talks.`, CONTOUR_FRAG,
    { lines: 32, speed: 0.05, scale: 1.6, sparkle: 0.5, ...vec3("low", NEOS.purple.map((v) => v * 1.6)), ...vec3("high", NEOS.cyan), ...vec3("bg", [0.015, 0.01, 0.035]) },
    { level: "Audio level as in lesson 06: the lines glow brighter when it is loud.",
      shader: `Open Fragment Code: h is the height; v = h x lines; a line is where v is close to a whole number.
        lines, speed (very slow: 0.05) and scale are SEL controls; low and high colour the valleys and the hills.` });
}

function tunnel(): Lesson {
  return levelLook("16d · Ring tunnel", `
    After Ducky 3D's tunnel loops: a tunnel of ring bands, three colours in turn, flying towards you, its far end drifting.
    The trick: depth = 1 / distance from the centre. Bands in depth are rings on the screen, crowding towards the middle.
    Grooves along the bands and darkness at the far end make it read as a solid tube.`, TUNNEL_FRAG,
    { rings: 7, twist: 1.5, speed: 0.6, ...vec3("colA", NEOS.blue.map((v) => v * 1.5)), ...vec3("colB", NEOS.cyan), ...vec3("colC", NEOS.green), ...vec3("bg", [0, 0, 0.01]) },
    { level: "Audio level as in lesson 06: loud = a faster flight.",
      shader: `Open Fragment Code: z is the depth, u the position along the tunnel; id = which band, f = where in it.
        rings, twist, speed and the three band colours are SEL controls.` });
}

function halftone(): Lesson {
  const L = new Lesson();
  L.intro("16e · Halftone logo", `
    After Ducky 3D's graphic-design looks: the logo printed as halftone dots, twice, cyan and pink a little apart, like a misprint.
    Each dot is as big as the logo is dense under it; a slow wave runs through the dot sizes, and faint dots move outside the logo too.
    The level of the room pulls the two prints apart. Any logo with alpha works: pick another image in SEL.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: the two prints split further when it is loud.");
  const level = loudness(L, seq);
  L.part("The logo", "Only its alpha (the shape) is used; the colours come from colA and colB.");
  const logo = logoTexture(L, LOGO, "neoscon.png");
  L.at(1, 0);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  L.part("The shader", `Open Fragment Code: dots() is one print: a grid "rows" high; each dot asks how much of its cell the logo covers (a mipmap level, lesson 14).
    The picture adds two prints shifted against each other. rows, size, wave, split and the colours are SEL controls.`);
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": HALFTONE_FRAG, rows: 110, size: 0.7, wave: 0.6, split: 1, ...vec3("colA", NEOS.cyan), ...vec3("colB", [0.95, 0.35, 0.6]), ...vec3("bg", [0.015, 0.012, 0.03]) });
  const full = L.op(FULL);
  L.link(level, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(logo, "Texture", sh, "logo").link(logo, "Aspect Ratio", sh, "logoAspect");
  L.link(level, "Result", sh, "level").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

function burst(): Lesson {
  const L = new Lesson();
  L.intro("16f · Burst on the beat", `
    After Ducky 3D's audio visualizer: on every beat hundreds of sparks fly out of the centre, slow down and fade, a streak behind each.
    No particles on the CPU: the shader knows how long ago the beat was (env) and where each spark must be by now.
    Between beats a faint dust drifts, so the screen is never black.`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The beat", "As in lesson 05: bpm (SEL) -> Interval; on every beat a new random seed (a different burst), and the envelope restarts (1 -> 0 in 1.2 s).");
  const bpm = L.number("bpm", 60, [30, 180]);
  const ms = L.op("Ops.Math.Divide", { number1: 60000 });
  const beat = L.op("Ops.Trigger.Interval");
  L.link(bpm, "Value", ms, "number2").link(ms, "result", beat, "interval");
  const rnd = L.op("Ops.Math.TriggerRandomNumber_v2", { min: 0, max: 100 });
  L.link(beat, "trigger", rnd, "Generate");
  const env = L.op("Ops.Anim.SimpleAnim_v2", { start: 1, end: 0, duration: 1.2, "Wait for Reset": false });
  L.link(seq, "trigger 0", env, "exe").link(rnd, "next", env, "reset");
  L.part("The shader", `Open Fragment Code: sparksAt() is one ring of sparks; go is how far a spark has flown (fast out, slowing down), its streak lies behind it.
    sparks, reach and the colours are SEL controls: hot at the beat, cool as it fades.`);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": BURST_FRAG, sparks: 160, reach: 0.75, ...vec3("hot", SAND.cream), ...vec3("cool", SAND.coral), ...vec3("bg", SAND.dark.map((v) => v * 0.6)) });
  const full = L.op(FULL);
  L.link(env, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(env, "result", sh, "env").link(rnd, "result", sh, "seed").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

// ---- 16g-16j: light and particles with a logo, organic shapes ----

/** like levelLook, plus a logo texture (its alpha is the shape) on the uniforms logo / logoAspect */
function logoLook(title: string, intro: string, frag: string, values: Record<string, PortValue>, logo: [string, string], opts: { level: string; shader: string }): Lesson {
  const L = new Lesson();
  L.intro(title, intro);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", opts.level);
  const level = loudness(L, seq);
  L.part("The logo", "Only its alpha (the shape) is used; the colours are SEL controls. Pick another image with alpha in SEL.");
  const tex = logoTexture(L, logo[0], logo[1]);
  L.at(1, 0);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  L.part("The shader", opts.shader);
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": frag, ...values });
  const full = L.op(FULL);
  L.link(level, "Next", sh, "render").link(sh, "trigger", full, "render");
  L.link(tex, "Texture", sh, "logo").link(tex, "Aspect Ratio", sh, "logoAspect");
  L.link(level, "Result", sh, "level").link(info, "Aspect Ratio", sh, "aspect").link(timer, "Time", sh, "time");
  return L;
}

const LOGO_HEAD = "IN vec2 texCoord;\n" + `UNI sampler2D logo;
UNI float logoAspect; // hidden
UNI float aspect; // hidden
UNI float time; // hidden
UNI float level; // hidden
UNI float size; // range 0.2 0.9
`;

const RAYS_FRAG = LOGO_HEAD + `UNI float rays; // range 0 1.5
UNI float shine; // range 0 4
UNI vec3 colA; // color
UNI vec3 colB; // color
UNI vec3 bg; // color
` + LOGO_GLSL + `
// the light the logo gives off at a frame position: its shape, a little blurred (a coarser mipmap level), coloured left to right
vec3 emit(vec2 q, float texels)
{
    vec2 uv = logoUV(q, vec2(0.5), size, aspect, logoAspect);
    return mix(colA, colB, clamp(uv.x, 0.0, 1.0)) * logoCover(logo, uv, texels);
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    // the source of the rays wanders slowly behind the logo
    vec2 c = vec2(0.5) + vec2(sin(time * 0.31) * 0.16, cos(time * 0.23) * 0.1);
    float len = rays * (0.6 + 0.5 * level);
    // light shafts: walk from this pixel towards the source and add up the logo's light on the way, fading with distance
    vec3 acc = vec3(0.0);
    float w = 1.0, total = 0.0;
    float jitter = hash(tc * 913.0 + fract(time)) / 64.0;            // hides the steps
    for (int i = 0; i < 64; i++)
    {
        float k = float(i) / 64.0 + jitter;
        acc += emit(mix(tc, c, k * len), 16.0) * w;
        total += w;
        w *= 0.965;
    }
    vec3 col = bg + acc / total * shine * (1.0 + 0.8 * level);
    col += emit(tc, 64.0) * 0.35;                                    // a soft halo round the letters
    // the logo itself on top, almost white, a hint of its colour
    vec2 uv = logoUV(tc, vec2(0.5), size, aspect, logoAspect);
    float a = logoAlpha(logo, uv);
    col = mix(col, mix(vec3(1.0), mix(colA, colB, uv.x), 0.3), a);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    col *= 1.0 - 0.45 * smoothstep(0.4, 1.0, length(p * vec2(0.7, 1.0)));
    outColor = vec4(col + (hash(tc * 577.0 + fract(time) * 9.0) - 0.5) * 0.02, 1.0);
}`;

const EMBERS_FRAG = LOGO_HEAD + `UNI float density; // range 20 120
UNI float rise; // range 0 0.3
UNI vec3 hot; // color
UNI vec3 cool; // color
UNI vec3 bg; // color
` + LOGO_GLSL + `
// how much a frame position lies on the logo's outline (a soft band round its edges) and inside it
vec2 logoAt(vec2 q)
{
    vec2 uv = logoUV(q, vec2(0.5), size, aspect, logoAspect);
    float soft = logoCover(logo, uv, 12.0);
    return vec2(smoothstep(0.03, 0.3, soft) * smoothstep(0.98, 0.6, soft), logoCover(logo, uv, 2.0));
}

// one layer of embers: one per cell, rising; each lights up while it passes the logo's outline
vec3 embers(vec2 tc, float n, float speed, float seed)
{
    float drift = time * speed * n;
    vec2 g = tc * vec2(aspect, 1.0) * n - vec2(0.0, drift);
    vec2 cell = floor(g);
    vec2 home = vec2(hash(cell + seed), hash(cell + seed + 7.0)) * 0.6 + 0.2;
    home.x += 0.15 * sin(time * 0.7 + hash(cell + seed + 3.0) * 6.2832);   // they sway a little
    vec2 q = (cell + home + vec2(0.0, drift)) / n / vec2(aspect, 1.0);   // where this ember is in the frame
    vec2 l = logoAt(q);
    float b = (0.22 + 3.0 * l.x + 0.8 * l.y) * (1.0 + level);
    b *= step(0.2, hash(cell + seed + 11.0)) * (0.65 + 0.35 * sin(time * (3.0 + 5.0 * hash(cell + seed)) + seed));
    float r2 = dot(g - cell - home, g - cell - home);
    return mix(cool, hot, l.x) * b * (exp(-r2 / 0.006) + 0.4 * exp(-r2 / 0.05));
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    // three layers, near ones bigger and faster: depth
    vec3 col = embers(tc, density, rise, 1.0) + 0.6 * embers(tc, density * 1.7, rise * 0.6, 21.0) + 1.2 * embers(tc, density * 0.6, rise * 1.5, 47.0);
    vec2 l = logoAt(tc);
    col += bg + hot * l.x * 0.3 * (1.0 + level) + hot * l.y * 0.12;   // the outline glows faintly by itself
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    col *= 1.0 - 0.45 * smoothstep(0.4, 1.0, length(p * vec2(0.7, 1.0)));
    outColor = vec4(col + (hash(tc * 577.0 + fract(time) * 9.0) - 0.5) * 0.02, 1.0);
}`;

const BLOBS_FRAG = LOOK_HEAD + `UNI float blobs; // range 2 10
UNI float speed; // range 0 1
UNI float soft; // range 0.02 0.4
UNI vec3 colA; // color
UNI vec3 colB; // color
UNI vec3 colC; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + LOOK_TAIL + `
// smooth minimum: two shapes melt into each other within k
float smin(float a, float b, float k) { float h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0); return mix(b, a, h) - k * h * (1.0 - h); }

// distance to the blobs (negative inside): circles on slow, looping paths, melted together
float field(vec2 p)
{
    float t = time * speed;
    float d = 1e3;
    for (int i = 0; i < 10; i++)
    {
        float fi = float(i);
        if (fi >= blobs) break;
        vec2 c = vec2(sin(t * (0.5 + 0.17 * fi) + fi * 1.7) * 0.5 * aspect * 0.6, cos(t * (0.4 + 0.13 * fi) + fi * 2.3) * 0.28);
        float r = (0.08 + 0.07 * hash(vec2(fi, 1.0))) * (1.0 + 0.3 * level);
        d = smin(d, length(p - c) - r, soft);
    }
    return d;
}

// what lies behind the glass: a fine grid of lines and a soft colour field, so the bending shows
vec3 behind(vec2 q)
{
    vec2 g = abs(fract(q * 14.0) - 0.5);
    float lines = smoothstep(0.47, 0.5, max(g.x, g.y));
    float field = vnoise(q * 2.0 + time * 0.05);
    return bg + mix(colA, colC, field) * (0.08 + 0.1 * field) + colB * lines * 0.22;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float d = field(p);
    vec2 e = vec2(0.002, 0.0);
    vec2 grad = vec2(field(p + e.xy) - field(p - e.xy), field(p + e.yx) - field(p - e.yx)) / 0.004;
    // pretend the blobs are round in depth: flat on top in the middle, steep at the edge
    float t = clamp(-d / 0.14, 0.0, 1.0);
    float z = sqrt(1.0 - (1.0 - t) * (1.0 - t));
    vec3 n = normalize(vec3(grad * (1.0 - z), z + 0.05));
    vec3 L = normalize(vec3(-0.5, 0.6, 0.8));
    float diff = max(dot(n, L), 0.0);
    float spec = pow(max(dot(reflect(-L, n), vec3(0.0, 0.0, 1.0)), 0.0), 40.0);
    float fres = clamp(pow(1.0 - n.z, 1.4) * 1.5, 0.0, 1.0);
    // glass: what lies behind, bent by the surface (more at the steep rims), each colour a little differently (dispersion)
    vec2 bend = n.xy * (1.0 - z) * 0.09 + n.xy * 0.02;
    vec3 seen = vec3(behind(p - bend * 0.9).r, behind(p - bend).g, behind(p - bend * 1.12).b) * 1.6;
    // tinted by the glass, a shimmer at the rims between two colours (like a soap film), a sharp highlight, a light inside
    vec3 film = mix(colB, colC, 0.5 + 0.5 * cos(6.2832 * (fres * 1.2 + p.y * 0.5 + time * 0.05)));
    vec3 body = seen * mix(vec3(1.0), colA * 1.5, 0.35) + colA * 0.12 * diff + film * fres * 0.9 + colB * 0.1 * t * t + vec3(1.0) * spec;
    float aa = fwidth(d);
    float inside = smoothstep(aa, -aa, d);
    // behind them: the grid, and a glow that fades with the distance to the nearest blob
    vec3 back = behind(p) + colC * 0.14 * exp(-max(d, 0.0) * 9.0) * (0.7 + 0.5 * level);
    outColor = vec4(finish(mix(back, body, inside), p, 0.6), 1.0);
}`;

const CELLS_FRAG = LOOK_HEAD + `UNI float cells; // range 2 16
UNI float speed; // range 0 1
UNI vec3 membrane; // color
UNI vec3 nucleus; // color
UNI vec3 bg; // color
` + SHAPES_GLSL + LOOK_TAIL + `
vec2 hash2(vec2 p) { return vec2(hash(p), hash(p + 17.3)); }

// cells: every grid cell holds one moving point; F1 = distance to the nearest point, F2 - F1 = distance to the wall
vec2 voronoi(vec2 g)
{
    vec2 ic = floor(g), f = fract(g);
    float f1 = 8.0, f2 = 8.0;
    for (int y = -1; y <= 1; y++)
    for (int x = -1; x <= 1; x++)
    {
        vec2 o = vec2(float(x), float(y));
        vec2 pt = o + 0.5 + 0.3 * sin(time * speed + 6.2832 * hash2(ic + o));
        float d = length(pt - f);
        if (d < f1) { f2 = f1; f1 = d; } else if (d < f2) f2 = d;
    }
    return vec2(f1, f2 - f1);
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    // noise bends the walls: no straight lines, nothing looks computed
    vec2 g = p * cells;
    g += (vec2(vnoise(g * 0.7 + time * 0.08), vnoise(g * 0.7 + 9.0 - time * 0.08)) - 0.5) * 0.45;
    vec2 v = voronoi(g);
    float aa = fwidth(v.y);
    float wall = 1.0 - smoothstep(0.008, 0.008 + aa * 1.5 + 0.012, v.y);
    float glow = exp(-v.y / 0.08) * (0.35 + 0.4 * level);
    float nuc = exp(-v.x * v.x / 0.012);
    float inner = smoothstep(0.0, 0.5, v.y) * 0.06;                   // the inside of a cell, faintly lit
    // a second, bigger layer far behind: depth
    vec2 w = voronoi(g * 0.45 + 31.0);
    float far = exp(-w.y / 0.1) * 0.12;
    vec3 col = bg + membrane * (wall * 0.9 + glow + far) + nucleus * (nuc * 0.5 + inner) * (0.8 + 0.6 * level);
    outColor = vec4(finish(col, p, 0.7), 1.0);
}`;

function logoRays(): Lesson {
  return logoLook("16g · Logo light rays", `
    The logo glows, and shafts of light stream out of its letters, as if a light stood behind it; the source wanders slowly, so the rays sweep.
    The trick (volumetric light, the 2D way): each pixel walks 64 steps towards the light source and adds up the logo's light it passes.
    Loud = longer, brighter rays. An opener or a sponsor moment.`, RAYS_FRAG,
    { size: 0.55, rays: 0.8, shine: 1.6, ...vec3("colA", NEOS.cyan), ...vec3("colB", NEOS.purple.map((v) => v * 1.8)), ...vec3("bg", [0.005, 0.005, 0.02]) },
    [LOGO, "neoscon.png"],
    { level: "Audio level as in lesson 06: the rays grow longer and brighter when it is loud.",
      shader: `Open Fragment Code: emit() is the logo's light at a place; the loop walks towards the source c and adds it up, weaker with each step.
        rays (how far the walk goes), shine, size and the colours are SEL controls. 64 texture reads a pixel: still cheap for a GPU.` });
}

function logoEmbers(): Lesson {
  return logoLook("16h · Logo from embers", `
    Embers rise through the dark; when one crosses the logo's outline it flares up. The outline is drawn by the sparks passing through it.
    No particles on the CPU: every cell of a moving grid holds one ember; the shader works out where it is and asks the logo how bright it should be.
    Three layers of embers, near ones bigger and faster, give depth. Loud = brighter.`, EMBERS_FRAG,
    { size: 0.75, density: 45, rise: 0.05, ...vec3("hot", SAND.sand), ...vec3("cool", SAND.coral.map((v) => v * 0.8)), ...vec3("bg", SAND.dark.map((v) => v * 0.5)) },
    [SANDSTORM, "sandstorm.png"],
    { level: "Audio level as in lesson 06: the embers burn brighter when it is loud.",
      shader: `Open Fragment Code: logoAt() says how much a place lies on the outline (x) and inside the logo (y); embers() is one layer.
        density, rise (speed), size and the colours are SEL controls: hot on the outline, cool elsewhere.` });
}

function blobs(): Lesson {
  return levelLook("16i · Glass blobs", `
    After Ducky 3D's organic loops: blobs of glass drifting and melting into each other; the grid behind them bends through the glass, its colours split a little at the rims.
    The melting is a smooth minimum (smin) of circle distances. The light pretends they are round in depth: a normal from the distance's slope,
    which bends what lies behind (refraction, each colour a little differently), plus a highlight and a soap-film shimmer at the rims. Loud = the blobs swell.`, BLOBS_FRAG,
    { blobs: 7, speed: 0.25, soft: 0.16, ...vec3("colA", NEOS.blue.map((v) => v * 1.3)), ...vec3("colB", NEOS.cyan), ...vec3("colC", NEOS.purple.map((v) => v * 1.8)), ...vec3("bg", [0.01, 0.008, 0.03]) },
    { level: "Audio level as in lesson 06: the blobs swell.",
      shader: `Open Fragment Code: field() is the distance to the blobs (smin melts them); grad its slope, n the normal for the light.
        blobs (how many), speed, soft (how far they melt) and the colours are SEL controls.` });
}

function cells(): Lesson {
  return levelLook("16j · Organic cells", `
    Living cells as under a microscope: glowing walls in coral, a sand-coloured nucleus in each, a second layer of bigger cells far behind.
    Voronoi: every grid cell holds one moving point, and a pixel belongs to the nearest one; the walls lie where two are equally near.
    Noise bends the walls, so nothing looks computed. Loud = the walls glow.`, CELLS_FRAG,
    { cells: 5, speed: 0.4, ...vec3("membrane", SAND.coral), ...vec3("nucleus", SAND.sand), ...vec3("bg", SAND.deep) },
    { level: "Audio level as in lesson 06: the walls glow brighter.",
      shader: `Open Fragment Code: voronoi() returns the distance to the nearest point (the nucleus) and to the wall.
        cells (how many across), speed and the colours are SEL controls. Try petrol walls on black.` });
}

// ---- the same looks from cables ops: every step an op you can see (VizTexture) and change, no code ----

const OPS_NOTE = "Every step is an op: link any texture_out into a VizTexture to see that step alone; change a value and watch.";

/** Timer x factor: a slowly running number for noise and stripes */
function clock(L: Lesson, factor: number): string {
  const timer = L.op("Ops.Anim.Timer_v2");
  const mul = L.op("Ops.Math.Multiply", { number2: factor });
  L.link(timer, "Time", mul, "number1");
  return mul;
}

/** the level mapped to a range, for one port of an op */
function levelTo(L: Lesson, level: string, lo: number, hi: number): string {
  const map = L.op("Ops.Math.MapRange", { "old min": 0, "old max": 1, "new min": lo, "new max": hi });
  L.link(level, "Result", map, "value");
  return map;
}

/** a colour as the r, g, b values of RgbMath (c*x): tints a grey picture */
const tint = (c: number[], k = 1) => ({ Operation: "c*x", r: c[0] * k, g: c[1] * k, b: c[2] * k });

/** a quarter-size blurred, brightened copy of a texture: the glow (lesson 09) */
function glow(L: Lesson, src: [string, string], amount: number, gain: number): [string, string] {
  const small = L.op(COMPOSE, { Size: "Manual", Width: 480, Height: 270 });
  const blur = L.op("Ops.Gl.ImageCompose.Blur", { amount });
  const boost = L.op("Ops.Gl.ImageCompose.Math.RgbMath", tint([1, 1, 1], gain));
  L.link(src[0], src[1], small, "Base Texture").link(small, "Next", blur, "render").link(blur, "trigger", boost, "Render");
  return [small, boost];
}

/** a colour control: variables "<name> R", "<name> G", "<name> B" (the switcher shows one colour picker). Returns
 *  the three readers, each times k (a Multiply) when k is not 1: colours above 1 brighten. */
function colorVar(L: Lesson, name: string, c: number[], k = 1): [string, string][] {
  return ["R", "G", "B"].map((ch, i) => {
    const get = L.number(`${name} ${ch}`, Math.round(c[i] * 1000) / 1000, [0, 1]);
    if (k === 1) return [get, "Value"] as [string, string];
    const m = L.op("Ops.Math.Multiply", { number2: k });
    L.link(get, "Value", m, "number1");
    return [m, "result"] as [string, string];
  });
}

/** a colour's three readers into an op's r, g, b ports */
function linkRGB(L: Lesson, rgb: [string, string][], op: string, ports = ["r", "g", "b"]) {
  rgb.forEach(([o, p], i) => L.link(o, p, op, ports[i]));
}

/** a x b (b a number or a port): a Multiply, out "result" */
function times(L: Lesson, a: [string, string], b: number | [string, string]): string {
  const m = L.op("Ops.Math.Multiply", typeof b === "number" ? { number2: b } : {});
  L.link(a[0], a[1], m, "number1");
  if (typeof b !== "number") L.link(b[0], b[1], m, "number2");
  return m;
}

/** Timer x a variable (x k): a running number whose speed is a control */
function clockVar(L: Lesson, speed: string, k = 1): string {
  const timer = L.op("Ops.Anim.Timer_v2");
  return k === 1 ? times(L, [timer, "Time"], [speed, "Value"]) : L.product([timer, "Time"], [speed, "Value"], k);
}

/** the level mapped from lo x v to hi x v, v a variable: MapRange whose ends follow a control */
function levelToVar(L: Lesson, level: string, v: string, lo: number, hi: number): string {
  const map = L.op("Ops.Math.MapRange", { "old min": 0, "old max": 1 });
  L.link(level, "Result", map, "value").link(times(L, [v, "Value"], lo), "result", map, "new min").link(times(L, [v, "Value"], hi), "result", map, "new max");
  return map;
}

/** the background colour under a dark picture: Color_v2, blend lighten (dark parts take it, bright ones stay) */
function backdrop(L: Lesson, c: number[]): string {
  const op = L.op("Ops.Gl.ImageCompose.Color_v2", { Amount: 1, "Blend Mode": "lighten" });
  linkRGB(L, colorVar(L, "bg", c), op);
  return op;
}

const OPS_CONTROLS = "The controls (SEL in the switcher) have the names of the shader version's: each is a variable, linked to the ops' ports.";

function contoursOps(): Lesson {
  const L = new Lesson();
  L.intro("16c · Noise landscape, 3D from ops", `
    The flowing landscape of 16c as a real 3D surface: a flat plane of many small squares, lifted by a noise texture (VertexDisplacementMap),
    drawn as glowing wire lines over a dark fill (WireframeMaterial). The noise moves, so the camera seems to fly over hills; fog hides the far end.
    ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: loud = higher hills.");
  const level = loudness(L, seq);
  L.part("Controls", `lines: grid lines across the plane. speed: how fast you fly. scale: how big the hills are (in the noise).
    low: the lines' colour, high: the light from one side, bg: the fill between the lines and the background.`);
  const lines = L.number("lines", 70, [20, 160]);
  const speed = L.number("speed", 0.3, [0, 1]);
  const scale = L.number("scale", 3, [0.5, 8]);
  const low = colorVar(L, "low", NEOS.purple, 2);
  const high = colorVar(L, "high", NEOS.cyan, 2);
  const bgRgb = colorVar(L, "bg", [0.01, 0.005, 0.03]);
  L.part("1 · The heights", `A small texture (256 x 256) of PerlinNoise: white = high. Its Y runs with time x speed: the landscape moves towards
    the camera. Nothing of it is seen, it only lifts the plane.`);
  const hc = L.op(COMPOSE, { Size: "Manual", Width: 256, Height: 256 });
  const noise = L.op("Ops.Gl.ImageCompose.Noise.PerlinNoise_v2", { Scale: 3, Harmonics: "3", Amount: 1, "Blend Mode": "normal" });
  L.link(hc, "Next", noise, "render").link(scale, "Value", noise, "Scale").link(clockVar(L, speed), "result", noise, "Y");
  L.part("2 · The plane in 3D", `RenderToTexture (4x MSAA) -> Perspective (60 degrees) -> Transform: the plane lies 0.6 below the eye, its middle
    4 units ahead. WireframeMaterial: lines in "low", filled with "bg". VertexDisplacementMap: lifts every corner along Y by the noise
    (Extrude follows the level). Rectangle_v4 (axis xz: lying flat, 12 x 12, "lines" columns and rows) is the plane.`);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { MSAA: "4x" });
  const persp = L.op("Ops.Gl.Perspective", { "fov y": 60, "frustum near": 0.1, "frustum far": 40 });
  const place = L.op("Ops.Graphics.Transform", { posY: -0.6, posZ: -4 });
  const wire = L.op("Ops.Gl.Shader.WireframeMaterial_v2", { width: 1.2, fill: true, "Fill A": 1, "diffuse A": 1 });
  linkRGB(L, low, wire, ["diffuse r", "diffuse g", "diffuse b"]);
  linkRGB(L, bgRgb, wire, ["Fill R", "Fill G", "Fill B"]);
  const disp = L.op("Ops.Gl.ShaderEffects.VertexDisplacementMap_v5", { Extrude: 0.8, Axis: "Y" });
  const plane = L.op("Ops.Graphics.Meshes.Rectangle_v4", { width: 12, height: 12, axis: "xz", "num columns": 70, "num rows": 70 });
  L.link(rtt, "trigger", persp, "render").link(persp, "trigger", place, "render").link(place, "trigger", wire, "render").link(wire, "trigger", disp, "Render");
  L.link(disp, "trigger", plane, "render").link(hc, "texture_out", disp, "Texture").link(levelTo(L, level, 0.8, 1.6), "result", disp, "Extrude");
  L.link(lines, "Value", plane, "num columns").link(lines, "Value", plane, "num rows");
  L.part("3 · Fog", "Fog_v4 by the depth of each pixel: from 3 units on towards the background colour, all of it at 11. Near and far plane as in Perspective.");
  const fogC = L.op(COMPOSE);
  const fog = L.op("Ops.Gl.ImageCompose.Fog_v4", { "Fog Start": 3, "Fog End": 11, "Fog Density": 1, nearplane: 0.1, farplane: 40, "Fog A": 1 });
  linkRGB(L, bgRgb, fog, ["Fog R", "Fog G", "Fog B"]);
  L.link(rtt, "texture", fogC, "Base Texture").link(fogC, "Next", fog, "render").link(rtt, "textureDepth", fog, "Depth Texture");
  L.part("4 · Glow and finish", `A glow (lesson 09; the level brightens it), light in "high" from one side (Gradient, multiply), a band of "high" light
    along the horizon (Gradient Y, add: dark, light, dark), vignette, grain.`);
  const [small, boost] = glow(L, [fogC, "texture_out"], 3, 1.2);
  const g = levelTo(L, level, 1.2, 2.5);
  L.link(g, "result", boost, "r").link(g, "result", boost, "g").link(g, "result", boost, "b");
  const fin = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: "add" });
  const side = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "X", Pos: 0.5, Amount: 0.35, "Blend Mode": "multiply", r2: 1, g2: 1, b2: 1, r3: 1, g3: 0.8, b3: 1.4 });
  linkRGB(L, high, side);
  const sky = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "Y", Pos: 0.5, Width: 4, Smoothstep: true, Amount: 0.6, "Blend Mode": "add", r: 0, g: 0, b: 0, r3: 0, g3: 0, b3: 0 });
  linkRGB(L, high.map((c) => [times(L, c, 0.5), "result"] as [string, string]), sky, ["r2", "g2", "b2"]);
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.2, Sharp: 0.4, Strength: 0.8, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(fogC, "texture_out", fin, "Base Texture").link(fin, "Next", add, "render").link(small, "texture_out", add, "Image");
  L.link(add, "trigger", side, "Render").link(side, "Next", sky, "Render").link(sky, "Next", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 1", hc, "Render").link(seq, "trigger 2", rtt, "render").link(seq, "trigger 3", fogC, "Render").link(seq, "trigger 4", small, "Render");
  L.link(seq, "trigger 5", fin, "Render").link(seq, "trigger 6", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

function logoRaysOps(): Lesson {
  const L = new Lesson();
  L.intro("16g · Logo light rays, from ops", `
    The look of 16g from ops: the logo drawn into a texture, ZoomBlur smears it towards a point (the light source) and that smear is the rays;
    the sharp logo on top. Two SineAnims move the source; the level makes the rays longer.
    ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: it sets ZoomBlur's strength (the rays' length).");
  const level = loudness(L, seq);
  L.part("Controls", `size: the logo's width (part of the frame). rays: how long the rays are (0 .. 1). shine: how bright, colA: their colour.
    bg: the background.`);
  const size = L.number("size", 0.55, [0.2, 0.9]);
  const rays = L.number("rays", 1, [0, 1]);
  const shine = L.number("shine", 3, [0, 6]);
  const colA = colorVar(L, "colA", [0.55, 0.85, 1]);
  L.part("The logo", `Texture_v3 loads it. DrawImage: Aspect Ratio keeps its shape, Transform / Scale makes it smaller: Scale is how much of the
    texture fits, so 1 / size (Divide).`);
  const logo = logoTexture(L, LOGO, "neoscon.png");
  const inv = L.op("Ops.Math.Divide", { number1: 1 });
  L.link(size, "Value", inv, "number2");
  const draw = (blend: string) => {
    const d = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: blend, "Aspect Ratio": true, Position: 0.5, "Clip Repeat": true, Transform: true, "Scale X": 1.8, "Scale Y": 1.8 });
    L.link(inv, "result", d, "Scale X").link(inv, "result", d, "Scale Y");
    return d;
  };
  const icL = L.op(COMPOSE, { Size: "Manual", Width: 960, Height: 540 });
  const d1 = draw("normal");
  L.link(icL, "Next", d1, "render").link(logo, "Texture", d1, "Image");
  L.part("The rays", `ZoomBlur samples every pixel along the way to a centre and averages: bright letters smear outwards into shafts.
    Its X / Y (-1 .. 1) is the light source: two SineAnims move it slowly. Strength: the level mapped to rays x 0.75 .. rays x 0.97.
    RgbMath: colA x shine.`);
  const sx = L.op("Ops.Anim.SineAnim", { frequency: 0.31, amplitude: 0.35 });
  const sy = L.op("Ops.Anim.SineAnim", { Mode: "Cosine", frequency: 0.23, amplitude: 0.2 });
  const icR = L.op(COMPOSE, { Size: "Manual", Width: 960, Height: 540 });
  const zoom = L.op("Ops.Gl.ImageCompose.ZoomBlur_v2", { Strength: 0.85, Samples: 40 });
  const bright = L.op("Ops.Gl.ImageCompose.Math.RgbMath", { Operation: "c*x" });
  L.link(icL, "texture_out", icR, "Base Texture").link(icR, "Next", zoom, "render").link(zoom, "trigger", bright, "Render");
  L.link(sx, "result", zoom, "X").link(sy, "result", zoom, "Y").link(levelToVar(L, level, rays, 0.75, 0.97), "result", zoom, "Strength");
  linkRGB(L, colA.map((c) => [times(L, c, [shine, "Value"]), "result"] as [string, string]), bright);
  L.part("Together", "The rays, the sharp logo over them (DrawImage, normal), the background, vignette, grain.");
  const fin = L.op(COMPOSE);
  const d2 = draw("normal");
  const bgR = backdrop(L, [0, 0, 0.01]);
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.2, Sharp: 0.4, Strength: 0.7, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(icR, "texture_out", fin, "Base Texture").link(fin, "Next", d2, "render").link(logo, "Texture", d2, "Image").link(d2, "trigger", bgR, "render").link(bgR, "trigger", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 1", sx, "exe").link(sx, "Trigger out", sy, "exe").link(sy, "Trigger out", icL, "Render");
  L.link(seq, "trigger 2", icR, "Render").link(seq, "trigger 3", fin, "Render").link(seq, "trigger 4", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

function tunnelOps(): Lesson {
  const L = new Lesson();
  L.intro("16d · Ring tunnel, 3D from ops", `
    The tunnel of 16d as a real 3D scene: hexagonal rings in a row along the view, flying towards the camera. A point light at the camera
    lights them, fog swallows the far ones: the depth comes by itself. Three loops draw every third ring in
    its own colour. Rendered into a texture, then glow, vignette and grain as in the other looks.
    ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: loud = brighter light.");
  const level = loudness(L, seq);
  L.part("Controls", `rings: how many (in all three loops). twist: how far each ring is turned against the one before. speed: how fast they fly.
    colA, colB, colC: the rings' colours. bg: the background.`);
  const rings = L.number("rings", 36, [9, 90]);
  const twist = L.number("twist", 1, [0, 3]);
  const speed = L.number("speed", 1, [0, 3]);
  const cols = [colorVar(L, "colA", NEOS.blue, 1.6), colorVar(L, "colB", NEOS.cyan), colorVar(L, "colC", NEOS.green)];
  L.part("Camera and light", `RenderToTexture: everything below is drawn into a texture (4x MSAA: smooth edges). Perspective: 70 degrees wide; cables puts
    the camera at 0, 0, 2 looking down -Z. PointLight at the camera; its Intensity follows the level. (Its Radius does not darken far things: PhongMaterial
    measures the distance after normalizing it, always 1. Fog does that job below.)
    Transform turns the whole tunnel slowly.`);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { MSAA: "4x" });
  const persp = L.op("Ops.Gl.Perspective", { "fov y": 70, "frustum near": 0.1, "frustum far": 60 });
  const light = L.op("Ops.Gl.Phong.PointLight_v5", { X: 0, Y: 0, Z: 2, Intensity: 3, R: 1, G: 1, B: 1 });
  const spin = L.op("Ops.Graphics.Transform");
  const loops = L.op("Ops.Trigger.Sequence");
  L.link(seq, "trigger 1", rtt, "render").link(rtt, "trigger", persp, "render").link(persp, "trigger", light, "Trigger In").link(light, "Trigger Out", spin, "render");
  L.link(spin, "trigger", loops, "exe").link(levelTo(L, level, 1.1, 2.2), "result", light, "Intensity");
  const t = clockVar(L, speed);
  L.link(times(L, [t, "result"], 12), "result", spin, "rotZ");
  L.part("The rings", `Every ring is 1.2 behind the one before. The time (x speed) modulo 3.6 moves them all towards the camera and starts over
    after three rings: the ring that passes the camera comes back at the far end. Loop k draws rings k, k + 3, k + 6 ... :
    z = -(3 i + k) x 1.2 + time mod 3.6, turned by i x twist x 15 degrees. Circle_v4 with 6 segments and an inner radius is a flat hexagonal ring;
    PhongMaterial (double sided, little specular: light and camera are on one axis, a shine would make every far ring white) lets the light fall on it.`);
  const per = times(L, [rings, "Value"], 1 / 3);
  const move = L.op("Ops.Math.Modulo", { number2: 3.6 });
  L.link(t, "result", move, "number1");
  const turn = times(L, [twist, "Value"], 15);
  cols.forEach((rgb, k) => {
    L.at(k + 1, 0);
    const mat = L.op("Ops.Gl.Phong.PhongMaterial_v7", { A: 1, "Double Sided Material": true, Shininess: 12, "Specular Amount": 0.3 });
    linkRGB(L, rgb, mat, ["R", "G", "B"]);
    const rep = L.op("Ops.Trigger.Repeat_v2", { Repeats: 12 });
    const z0 = times(L, [rep, "index"], -3.6);
    const off = L.op("Ops.Math.Sum", { number2: -1.2 * k });
    const z = L.op("Ops.Math.Sum");
    const rot = times(L, [rep, "index"], [turn, "result"]);
    const tr = L.op("Ops.Graphics.Transform");
    const ring = L.op(CIRCLE, { radius: 1.3, innerRadius: 0.88, segments: 6 });
    L.link(loops, `trigger ${k}`, mat, "Trigger In").link(mat, "Trigger Out", rep, "Execute").link(per, "result", rep, "Repeats");
    L.link(move, "result", off, "number1").link(z0, "result", z, "number1").link(off, "result", z, "number2");
    L.link(rep, "Next", tr, "render").link(z, "result", tr, "posZ").link(rot, "result", tr, "rotZ").link(tr, "trigger", ring, "render");
  });
  L.part("Fog", `RenderToTexture also gives the depth of every pixel (textureDepth). Fog_v4 mixes the picture towards a colour by that depth:
    from 2 units on, fully dark at 14. Its near and far plane must be the Perspective's (0.1, 60).`);
  const fogC = L.op(COMPOSE);
  const fog = L.op("Ops.Gl.ImageCompose.Fog_v4", { "Fog Start": 2, "Fog End": 14, "Fog Density": 1, nearplane: 0.1, farplane: 60, "Fog R": 0, "Fog G": 0, "Fog B": 0, "Fog A": 1 });
  L.link(rtt, "texture", fogC, "Base Texture").link(fogC, "Next", fog, "render").link(rtt, "textureDepth", fog, "Depth Texture");
  L.part("Glow and finish", "A glow of the rings (lesson 09), the background behind (lighten), a little chromatic aberration, vignette, grain.");
  const [small] = glow(L, [fogC, "texture_out"], 6, 1.2);
  const fin = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: "add" });
  const bgT = backdrop(L, [0, 0, 0.02]);
  const ca = L.op("Ops.Gl.ImageCompose.ChromaticAberration_v2", { Pixel: 1.5, Amount: 1 });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.2, Sharp: 0.4, Strength: 0.8, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(fogC, "texture_out", fin, "Base Texture").link(fin, "Next", add, "render").link(small, "texture_out", add, "Image");
  L.link(add, "trigger", bgT, "render").link(bgT, "trigger", ca, "render").link(ca, "trigger", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 2", fogC, "Render").link(seq, "trigger 3", small, "Render").link(seq, "trigger 4", fin, "Render").link(seq, "trigger 5", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

function cellsOps(): Lesson {
  const L = new Lesson();
  L.intro("16j · Organic cells, 3D from ops", `
    The cells of 16j as a real 3D cluster, like frog spawn under a microscope: many soft, glossy spheres of slightly different sizes,
    packed into a ball that slowly turns. Each cell is a see-through coral membrane with a brighter nucleus inside; the membranes wobble.
    All cells are drawn by one MeshInstancer (one draw call), the nuclei by a second one at the same places. Fog gives the depth, a glow the light.
    ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: loud = the membranes wobble more and glow brighter.");
  const level = loudness(L, seq);
  L.part("Controls", `cells: how many. speed: how fast the cluster turns and the membranes flow. membrane: the cells' colour,
    nucleus: the colour inside. bg: the background (and the fog).`);
  const cells = L.number("cells", 160, [10, 250]);
  const speed = L.number("speed", 0.3, [0, 1]);
  const membrane = colorVar(L, "membrane", SAND.coral, 1.4);
  const nucleus = colorVar(L, "nucleus", SAND.sand, 1.3);
  const bgRgb = colorVar(L, "bg", SAND.deep);
  L.part("1 · The light, as a picture", `A MatCap (lesson 16i): a small round picture of a lit ball, its middle is what faces the camera, its edge what turns away.
    Here in greys, the materials colour it. Dark in the middle, bright at the edge: a thin membrane is seen through where it faces you
    and thick at its rim, so it looks translucent. A soft white CircleTexture top left is the gloss.`);
  const mc = L.op(COMPOSE, { Size: "Manual", Width: 256, Height: 256 });
  const shade = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "Radial", Pos: 0.55, Width: 1, Smoothstep: true,
    r: 0.08, g: 0.08, b: 0.08, r2: 0.3, g2: 0.3, b2: 0.3, r3: 1, g3: 1, b3: 1 });
  const gloss = L.op("Ops.Gl.ImageCompose.CircleTexture_v4", { Size: 0.1, "Pos X": -0.28, "Pos Y": 0.3, fallOff: "SmoothStep", "fade Out": 0.2, r: 1, g: 1, b: 1, a: 1, Amount: 0.8, "Blend Mode": "add" });
  L.link(seq, "trigger 1", mc, "Render").link(mc, "Next", shade, "Render").link(shade, "Next", gloss, "Render");
  L.part("2 · Where the cells are", `PointsSphereRandom: "cells" points around a sphere of radius 0.45, each moved up to 0.4 in or out
    (Random distance from sphere): a ball of cells, x y z after another.
    RandomNumbersArray (three numbers per cell): its size along x, y, z, a little different each: round, but not perfect.
    A second one: how each cell is turned (degrees), so their wobbles differ.`);
  const where = L.op("Ops.Array.PointArray.PointsSphereRandom", { "Amount of points": 160, "Sphere size": 0.45, "Random seed": 4, "Random distance from sphere": 0.4 });
  const sizes = L.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 160, Mode: "ABC", "Random Seed ": 2, "Min A": 0.75, "Max A": 1.2, "Min B": 0.75, "Max B": 1.2, "Min C": 0.75, "Max C": 1.2 });
  const turns = L.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 160, Mode: "ABC", "Random Seed ": 5, "Min A": 0, "Max A": 360, "Min B": 0, "Max B": 360, "Min C": 0, "Max C": 360 });
  L.link(cells, "Value", where, "Amount of points").link(cells, "Value", sizes, "Num Values").link(cells, "Value", turns, "Num Values");
  L.part("3 · The cluster in 3D", `RenderToTexture (4x MSAA) -> Perspective (45 degrees; the camera at 0, 0, 2) -> Transform turns the cluster
    (time x speed x 12 degrees around Y, a little around X). Sequence: the nuclei first, then the membranes over them.
    Nuclei: MatCapMaterial in "nucleus" -> a small Sphere_v3 (Render off: it only hands on its geometry) -> MeshInstancer draws it at every point.
    Membranes: MatCapMaterial in "membrane", Opacity 0.6 (the nucleus shines through) -> PerlinAreaDeform (Mul Normal: pushes the surface
    in and out along its normal by 3D noise; Scroll Z = time x speed lets it flow; Strength follows the level) -> the bigger sphere -> MeshInstancer.
    Calc Normals needs tangents, which MatCapMaterial only reads with a normal map: a flat one (0.5 0.5 1, intensity 0).`);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { MSAA: "4x" });
  const persp = L.op("Ops.Gl.Perspective", { "fov y": 45, "frustum near": 0.1, "frustum far": 20 });
  const t = clockVar(L, speed);
  const turn = L.op("Ops.Graphics.Transform", { posZ: -0.6, rotX: 18 });
  const both = L.op("Ops.Trigger.Sequence");
  L.link(seq, "trigger 2", rtt, "render").link(rtt, "trigger", persp, "render").link(persp, "trigger", turn, "render").link(turn, "trigger", both, "exe");
  L.link(times(L, [t, "result"], 12), "result", turn, "rotY");
  const flat = L.op(COMPOSE, { Size: "Manual", Width: 8, Height: 8 });
  const up = L.op("Ops.Gl.ImageCompose.Color_v2", { r: 0.5, g: 0.5, b: 1, Amount: 1, "Blend Mode": "normal" });
  L.link(seq, "trigger 0", flat, "Render").link(flat, "Next", up, "render");
  const layer = (rgb: [string, string][], radius: number, opacity: number) => {
    const mat = L.op("Ops.Gl.Shader.MatCapMaterial_v3", { Opacity: opacity, "Normal Map Intensity": 0 });
    linkRGB(L, rgb, mat);
    L.link(mc, "texture_out", mat, "MatCap").link(flat, "texture_out", mat, "Normal");
    const ball = L.op("Ops.Graphics.Meshes.Sphere_v3", { radius, stacks: 32, slices: 32, Render: false });
    const inst = L.op("Ops.Gl.MeshInstancer_v4");
    L.link(ball, "trigger", inst, "exe").link(ball, "geometry", inst, "geom");
    L.link(where, "Array out", inst, "positions").link(sizes, "Array Out", inst, "Scale Array").link(turns, "Array Out", inst, "Rotations");
    return { mat, ball };
  };
  L.at(1, 0);
  const nuc = layer(nucleus, 0.06, 1);
  L.link(both, "trigger 0", nuc.mat, "Render").link(nuc.mat, "Next", nuc.ball, "render");
  L.at(2, 0);
  const mem = layer(membrane, 0.17, 0.6);
  const deform = L.op("Ops.Gl.ShaderEffects.PerlinAreaDeform_v4", { Scale: 9, Size: 10, Strength: 0.025, Falloff: 0.9, Output: "Mul Normal", "Calc Normals": true });
  L.link(both, "trigger 1", mem.mat, "Render").link(mem.mat, "Next", deform, "render").link(deform, "trigger", mem.ball, "render");
  L.link(t, "result", deform, "Scroll Z").link(levelTo(L, level, 0.025, 0.06), "result", deform, "Strength");
  L.part("4 · Fog", `Fog_v4 by the depth of each pixel (RenderToTexture's textureDepth): the cells at the back sink into "bg"; empty pixels
    (depth 1) are all fog, so the background is "bg" too. Near and far plane as in Perspective.`);
  const fogC = L.op(COMPOSE);
  const fog = L.op("Ops.Gl.ImageCompose.Fog_v4", { "Fog Start": 1.9, "Fog End": 4.2, "Fog Density": 1, nearplane: 0.1, farplane: 20, "Fog A": 1 });
  linkRGB(L, bgRgb, fog, ["Fog R", "Fog G", "Fog B"]);
  L.link(rtt, "texture", fogC, "Base Texture").link(fogC, "Next", fog, "render").link(rtt, "textureDepth", fog, "Depth Texture");
  L.part("5 · Glow and finish", `A glow of the cells (lesson 09; the level brightens it), vignette, grain.`);
  const [small, boost] = glow(L, [fogC, "texture_out"], 6, 1);
  const g = levelTo(L, level, 1, 2.2);
  L.link(g, "result", boost, "r").link(g, "result", boost, "g").link(g, "result", boost, "b");
  const fin = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 0.9, blendMode: "add" });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.25, Sharp: 0.4, Strength: 0.8, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(fogC, "texture_out", fin, "Base Texture").link(fin, "Next", add, "render").link(small, "texture_out", add, "Image");
  L.link(add, "trigger", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 3", fogC, "Render").link(seq, "trigger 4", small, "Render").link(seq, "trigger 5", fin, "Render").link(seq, "trigger 6", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

function irisOps(): Lesson {
  const L = new Lesson();
  L.intro("16a · Iris, 3D from ops", `
    The iris of 16a as a real 3D object: thousands of very thin boxes (fibres) standing like spokes around a black disc, the pupil.
    One box mesh, drawn by MeshInstancer at every point of a circle (CircularPoints) in a single draw call, each fibre with its own random length.
    Six rings of fibres, golden near the pupil, coral further out, dark at the edge; the eye turns and looks around slowly, a glow blooms over it.
    ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: loud = smaller pupil, longer fibres, brighter glow.");
  const level = loudness(L, seq);
  L.part("Controls", `fibers: fibres in each of the six rings (x 6 in all). pupil: its radius when quiet.
    inner: the colour near the pupil, outer: further out (both fade to dark at the edge). bg: the background.`);
  const fibers = L.number("fibers", 420, [100, 1000]);
  const pupilSize = L.number("pupil", 0.3, [0.12, 0.5]);
  const inner = colorVar(L, "inner", NEOS.yellow);
  const outer = colorVar(L, "outer", SAND.coral);
  L.part("Camera", `RenderToTexture (4x MSAA) -> Perspective (45 degrees; cables puts the camera at 0, 0, 2 looking down -Z).
    Transform: the eye 0.15 behind the origin, turning slowly around its axis (time x 4 degrees); two SineAnims tilt it (rotX, rotY):
    it looks around, and the tilt shows that it is 3D. A Sequence then draws the fibre mesh, the six rings and the pupil.`);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { MSAA: "4x" });
  const persp = L.op("Ops.Gl.Perspective", { "fov y": 45, "frustum near": 0.1, "frustum far": 20 });
  const tiltX = L.op("Ops.Anim.SineAnim", { frequency: 0.37, amplitude: 14 });
  const tiltY = L.op("Ops.Anim.SineAnim", { Mode: "Cosine", frequency: 0.23, amplitude: 18 });
  const eye = L.op("Ops.Graphics.Transform", { posZ: -0.15 });
  const parts = L.op("Ops.Trigger.Sequence");
  L.link(seq, "trigger 1", rtt, "render").link(rtt, "trigger", persp, "render").link(persp, "trigger", tiltX, "exe").link(tiltX, "Trigger out", tiltY, "exe");
  L.link(tiltY, "Trigger out", eye, "render").link(tiltX, "result", eye, "rotX").link(tiltY, "result", eye, "rotY").link(eye, "trigger", parts, "exe");
  L.link(times(L, [clock(L, 1), "result"], 4), "result", eye, "rotZ");
  L.part("The fibre", `Cube_v2 with Render Mesh off draws nothing; its geometry out is one fibre: a box 0.3 long (X) and 0.004 thin.
    MeshInstancer takes this geometry and draws it many times.`);
  const fibre = L.op("Ops.Graphics.Meshes.Cube_v2", { "Render Mesh": false, Width: 0.3, Height: 0.004, Length: 0.004 });
  L.link(parts, "trigger 0", fibre, "Render");
  L.part("Six rings of fibres", `Ring k: CircularPoints puts "fibers" points on a circle of radius 0.27 + k x 0.12 (Offset k x 0.37: no fibre lies
    behind the one of the ring before). Its Rotation array turns every box to point away from the centre: spokes.
    RandomNumbersArray (Mode ABC, one x y z per fibre, a different seed per ring) is the Scale Array: every fibre 0.4 .. 1.7 long, a little
    thicker or thinner, so the rings overlap and blur into one another. A second RandomNumbersArray (Mode ABCD: r g b a per fibre) is the Colors
    array: MeshInstancer multiplies the material's colour by it, so every fibre is a little brighter, darker, redder.
    MeshInstancer draws all fibres of a ring at once; its Scale follows the level.
    Each ring sits 0.06 further back (the iris is a shallow bowl) and has its own BasicMaterial colour: inner x 1, x 0.75, outer x 1,
    x 0.65, x 0.35, x 0.14: golden at the pupil, coral, dark at the edge.`);
  const grow = levelTo(L, level, 1, 1.3);
  const shades: [[string, string][], number][] = [[inner, 1], [inner, 0.75], [outer, 1], [outer, 0.65], [outer, 0.35], [outer, 0.14]];
  shades.forEach(([c, k], i) => {
    L.at(i + 1, 0);
    const tr = L.op("Ops.Graphics.Transform", { posZ: -0.06 * i });
    const mat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: 1, g: 1, b: 1, a: 1 });
    linkRGB(L, c.map((ch) => [times(L, ch, k), "result"] as [string, string]), mat);
    const ring = L.op("Ops.Array.PointArray.CircularPoints_v2", { Radius: 0.27 + 0.12 * i, "Round Segments": 420, Offset: 0.37 * i });
    const rnd = L.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 420, Mode: "ABC", "Random Seed ": i + 1, "Min A": 0.4, "Max A": 1.7, "Min B": 0.6, "Max B": 1.4, "Min C": 0.6, "Max C": 1.4 });
    const tone = L.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 420, Mode: "ABCD", "Random Seed ": i + 11, "Min A": 0.55, "Max A": 1.35, "Min B": 0.35, "Max B": 1.15, "Min C": 0.3, "Max C": 1, "Min D": 1, "Max D": 1 });
    const inst = L.op("Ops.Gl.MeshInstancer_v4");
    L.link(parts, `trigger ${i + 1}`, tr, "render").link(tr, "trigger", mat, "render").link(mat, "trigger", inst, "exe").link(fibre, "geometry", inst, "geom");
    L.link(fibers, "Value", ring, "Round Segments").link(fibers, "Value", rnd, "Num Values").link(fibers, "Value", tone, "Num Values").link(tone, "Array Out", inst, "Colors");
    L.link(ring, "Points", inst, "positions").link(ring, "Rotation", inst, "Rotations").link(rnd, "Array Out", inst, "Scale Array").link(grow, "result", inst, "Scale");
  });
  L.part("The pupil", `A black Circle_v4 a little in front of the fibres: the pupil. Its radius is pupil .. pupil x 0.6 with the level (it narrows when loud).
    A thin ring just outside it (radius x 1.045, innerRadius 0.97: they do not overlap) in inner x 2 is its glowing rim.`);
  const front = L.op("Ops.Graphics.Transform", { posZ: 0.03 });
  const black = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: 0, g: 0, b: 0, a: 1 });
  const disc = L.op(CIRCLE, { radius: 0.3, segments: 96 });
  const rimMat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: 1, g: 1, b: 1, a: 1 });
  linkRGB(L, inner.map((ch) => [times(L, ch, 2), "result"] as [string, string]), rimMat);
  const rim = L.op(CIRCLE, { radius: 0.31, innerRadius: 0.97, segments: 96 });
  const size = levelToVar(L, level, pupilSize, 1, 0.6);
  L.link(parts, "trigger 7", front, "render").link(front, "trigger", black, "render").link(black, "trigger", disc, "render").link(disc, "trigger", rimMat, "render").link(rimMat, "trigger", rim, "render");
  L.link(size, "result", disc, "radius").link(times(L, [size, "result"], 1.045), "result", rim, "radius");
  L.part("Glow and finish", `A strong glow (lesson 09; the level brightens it), drawn outwards by ZoomBlur: the fibres bloom like light.
    The background "bg" behind (lighten), a little chromatic aberration, vignette, grain.`);
  const [small, boost] = glow(L, [rtt, "texture"], 5, 0.8);
  const g = levelTo(L, level, 0.8, 1.8);
  L.link(g, "result", boost, "r").link(g, "result", boost, "g").link(g, "result", boost, "b");
  const rays = L.op("Ops.Gl.ImageCompose.ZoomBlur_v2", { Strength: 0.35, Samples: 30 });
  L.link(boost, "trigger", rays, "render");
  const fin = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: "add" });
  const bgI = backdrop(L, [0.012, 0.006, 0.004]);
  const ca = L.op("Ops.Gl.ImageCompose.ChromaticAberration_v2", { Pixel: 1.5, Amount: 1 });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.2, Sharp: 0.4, Strength: 0.85, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(rtt, "texture", fin, "Base Texture").link(fin, "Next", add, "render").link(small, "texture_out", add, "Image");
  L.link(add, "trigger", bgI, "render").link(bgI, "trigger", ca, "render").link(ca, "trigger", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 2", small, "Render").link(seq, "trigger 3", fin, "Render").link(seq, "trigger 4", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

function blobsOps(): Lesson {
  const L = new Lesson();
  L.intro("16i · Blob, 3D from ops", `
    An organic blob as a real 3D object: a sphere whose surface is pushed in and out by 3D noise (PerlinAreaDeform), slowly flowing.
    Its light comes from a MatCap: a small picture of a lit ball, built from ops; a glow surrounds it. The look of Ducky 3D's wobbly blobs,
    without the glass of 16i. ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: loud = the surface wobbles more.");
  const level = loudness(L, seq);
  L.part("Controls", `size: the blob's radius. speed: how fast the surface flows and the blob turns. wobble: how far the noise pushes the surface.
    colA: the blob, colB: its rim light. bg: the background.`);
  const size = L.number("size", 0.55, [0.3, 1.2]);
  const speed = L.number("speed", 0.3, [0, 1]);
  const wobble = L.number("wobble", 0.3, [0, 0.8]);
  const colA = colorVar(L, "colA", NEOS.blue, 1.3);
  const colB = colorVar(L, "colB", [0.75, 0.55, 1]);
  L.part("1 · The light, as a picture", `MatCap ("material capture"): a small round picture says how a surface looks for every direction it faces:
    its middle is what faces the camera, its edge what turns away. Built from ops (256 x 256): a radial Gradient from colA in the middle,
    darker, to colB at the edge (the rim light), and a soft white CircleTexture top left (the shine). Change it and the blob's light changes.`);
  const mc = L.op(COMPOSE, { Size: "Manual", Width: 256, Height: 256 });
  const shade = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "Radial", Pos: 0.65, Width: 1, Smoothstep: true });
  linkRGB(L, colA, shade);
  linkRGB(L, colA.map((c) => [times(L, c, 0.25), "result"] as [string, string]), shade, ["r2", "g2", "b2"]);
  linkRGB(L, colB, shade, ["r3", "g3", "b3"]);
  const shine = L.op("Ops.Gl.ImageCompose.CircleTexture_v4", { Size: 0.12, "Pos X": -0.3, "Pos Y": 0.3, fallOff: "SmoothStep", "fade Out": 0.18, r: 1, g: 1, b: 1, a: 1, Amount: 0.9, "Blend Mode": "add" });
  L.link(seq, "trigger 1", mc, "Render").link(mc, "Next", shade, "Render").link(shade, "Next", shine, "Render");
  L.part("2 · The blob", `RenderToTexture (4x MSAA) -> Perspective (45 degrees) -> Transform turns it (time x speed x 20 degrees). MatCapMaterial with the
    picture above. PerlinAreaDeform pushes every point of the sphere along its normal by 3D noise (Strength = wobble, more when loud;
    Scroll Z = time x speed lets it flow; Calc Normals: the light follows the new shape). Sphere_v3: 128 x 128, smooth enough.
    Calc Normals needs the mesh's tangents, which MatCapMaterial only reads with a normal map: so it gets a flat one (one colour,
    0.5 0.5 1 = "straight out", intensity 0).`);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { MSAA: "4x" });
  const persp = L.op("Ops.Gl.Perspective", { "fov y": 45, "frustum near": 0.1, "frustum far": 20 });
  const t = clockVar(L, speed);
  const turn = L.op("Ops.Graphics.Transform");
  L.link(seq, "trigger 2", rtt, "render").link(rtt, "trigger", persp, "render").link(persp, "trigger", turn, "render").link(times(L, [t, "result"], 20), "result", turn, "rotY");
  const flat = L.op(COMPOSE, { Size: "Manual", Width: 8, Height: 8 });
  const up = L.op("Ops.Gl.ImageCompose.Color_v2", { r: 0.5, g: 0.5, b: 1, Amount: 1, "Blend Mode": "normal" });
  L.link(seq, "trigger 0", flat, "Render").link(flat, "Next", up, "render");
  const mat = L.op("Ops.Gl.Shader.MatCapMaterial_v3", { "Normal Map Intensity": 0 });
  L.link(flat, "texture_out", mat, "Normal");
  const deform = L.op("Ops.Gl.ShaderEffects.PerlinAreaDeform_v4", { Scale: 1.3, Size: 10, Strength: 0.3, Falloff: 0.9, "Calc Normals": true });
  const ball = L.op("Ops.Graphics.Meshes.Sphere_v3", { radius: 0.8, stacks: 128, slices: 128 });
  L.link(turn, "trigger", mat, "Render").link(mc, "texture_out", mat, "MatCap").link(mat, "Next", deform, "render").link(deform, "trigger", ball, "render");
  L.link(size, "Value", ball, "radius").link(t, "result", deform, "Scroll Z").link(levelToVar(L, level, wobble, 1, 1.6), "result", deform, "Strength");
  L.part("3 · Glow and finish", "A glow of the blob (lesson 09), the background behind (lighten), vignette, grain.");
  const [small] = glow(L, [rtt, "texture"], 8, 0.8);
  const fin = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 0.8, blendMode: "add" });
  const bgB = backdrop(L, [0.01, 0.008, 0.03]);
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.2, Sharp: 0.4, Strength: 0.8, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(rtt, "texture", fin, "Base Texture").link(fin, "Next", add, "render").link(small, "texture_out", add, "Image");
  L.link(add, "trigger", bgB, "render").link(bgB, "trigger", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 3", small, "Render").link(seq, "trigger 4", fin, "Render").link(seq, "trigger 5", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

function glassCubesOps(): Lesson {
  const L = new Lesson();
  L.intro("16k · Glass cubes, 3D from ops", `
    Two big lattice cubes floating in the dark, slowly swaying, and inside each a row of thin glass slabs standing one behind the other.
    The lattice is thin boxes (Cube_v2) along the edges of a 4 x 4 x 4 grid, drawn by two nested loops; the slabs are thin boxes too,
    with a texture that is bright at the border and dark in the middle, used as colour and as opacity: glass with glowing edges.
    The front slabs are the brightest; loud = they flare. Fog and a glow do the rest.
    ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: loud = the glass slabs flare up and glow more.");
  const level = loudness(L, seq);
  L.part("Controls", `size: the cubes' edge length. cells: the lattice cells per edge. line: how thick the lattice lines are. slabs: glass slabs per cube.
    glass: how opaque the slabs are. sway: how far the cubes turn (degrees), speed: how fast.
    lines: the lattice colour, glow: the slabs' colour, bg: the background (the fog fades into it).`);
  const size = L.number("size", 1.6, [0.8, 2.4]);
  const cells = L.number("cells", 4, [1, 8]);
  const line = L.number("line", 0.012, [0.004, 0.04]);
  const slabs = L.number("slabs", 7, [2, 16]);
  const glass = L.number("glass", 0.85, [0, 1]);
  const sway = L.number("sway", 18, [0, 35]);
  const speed = L.number("speed", 0.3, [0, 1]);
  const lineRgb = colorVar(L, "lines", NEOS.green);
  const glowRgb = colorVar(L, "glow", [0.55, 1, 0.75]);
  const bgRgb = colorVar(L, "bg", [0.006, 0.022, 0.024]);
  L.part("1 · The glass texture", `A small texture (256 x 256) for the slabs: Color fills it dark grey, GridTexture with one cell draws a white frame
    around it (lighten: the frame stays, the inside keeps the grey), a Gradient darkens it towards the top. The slab material uses it twice:
    as colour and as opacity (its brightness), so the frame is solid and the middle is see-through glass.`);
  const gc = L.op(COMPOSE, { Size: "Manual", Width: 256, Height: 256 });
  const fill = L.op("Ops.Gl.ImageCompose.Color_v2", { Amount: 1, r: 0.12, g: 0.12, b: 0.12, A: 1, "Blend Mode": "normal" });
  const frame = L.op("Ops.Gl.ImageCompose.GridTexture_v2", { "Blend Mode": "lighten", Amount: 1, "Cells X": 1, "Cells Y": 1, "Line thickness X": 0.46, "Line thickness Y": 0.47, "Line red": 1, "Line green": 1, "Line Blue": 1 });
  const sheen = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "Y", Pos: 0.5, Amount: 1, "Blend Mode": "multiply", r: 1, g: 1, b: 1, r2: 0.8, g2: 0.8, b2: 0.8, r3: 0.45, g3: 0.45, b3: 0.45 });
  L.link(seq, "trigger 1", gc, "Render").link(gc, "Next", fill, "render").link(fill, "trigger", frame, "render").link(frame, "trigger", sheen, "Render");
  L.part("2 · Camera and the two cubes", `RenderToTexture (4x MSAA) -> Perspective (45 degrees; cables' camera is at 0, 0, 2 looking down -Z).
    Repeat_v2 runs twice, once per cube: index 0 is the far cube on the left, index 1 the near one on the right (far ones first: the glass
    is drawn back to front). Transform places it (x = -1.3 + index x 2.5, z = -4.2 + index x 1.4), tilts it 18 degrees forward and turns it: the sine (Math.Sine) of
    time x speed, times sway, plus 52 degrees for the left cube and -52 for the right. Sequence: first the lattice, then the glass.`);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { MSAA: "4x" });
  const persp = L.op("Ops.Gl.Perspective", { "fov y": 45, "frustum near": 0.1, "frustum far": 20 });
  const t = clockVar(L, speed);
  const swing = L.op("Ops.Math.Sine");
  L.link(t, "result", swing, "value");
  const cubes = L.op("Ops.Trigger.Repeat_v2", { Repeats: 2 });
  const place = L.op("Ops.Graphics.Transform", { rotX: 18 });
  const px = L.op("Ops.Math.Sum", { number2: -1.3 });
  const pz = L.op("Ops.Math.Sum", { number2: -4.2 });
  L.link(times(L, [cubes, "index"], 2.5), "result", px, "number1").link(times(L, [cubes, "index"], 1.4), "result", pz, "number1");
  const ry = L.op("Ops.Math.Sum");
  const side = L.op("Ops.Math.MapRange", { "old min": 0, "old max": 1, "new min": 52, "new max": -52 });
  L.link(cubes, "index", side, "value").link(times(L, [swing, "result"], [sway, "Value"]), "result", ry, "number1").link(side, "result", ry, "number2");
  const parts = L.op("Ops.Trigger.Sequence");
  L.link(seq, "trigger 2", rtt, "render").link(rtt, "trigger", persp, "render").link(persp, "trigger", cubes, "Execute").link(cubes, "Next", place, "render");
  L.link(px, "result", place, "posX").link(pz, "result", place, "posZ").link(ry, "result", place, "rotY").link(place, "trigger", parts, "exe");
  L.part("3 · The lattice", `BasicMaterial in "lines". Two nested Repeat_v2 (cells + 1 times each) give every pair i, j of grid positions
    a = i x size / cells - size / 2. For each pair three thin boxes: one along X at (0, a_i, a_j), one along Y at (a_i, 0, a_j), one along Z
    at (a_i, a_j, 0). Each box is a Cube_v2 that is size long and line thick: 3 x 25 boxes make the 4 x 4 x 4 lattice.`);
  const latMat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: 0.36, g: 0.71, b: 0.3, a: 1 });
  linkRGB(L, lineRgb, latMat);
  const n1 = L.op("Ops.Math.Sum", { number2: 1 });
  L.link(cells, "Value", n1, "number1");
  const step = L.op("Ops.Math.Divide");
  L.link(size, "Value", step, "number1").link(cells, "Value", step, "number2");
  const half = times(L, [size, "Value"], -0.5);
  const repI = L.op("Ops.Trigger.Repeat_v2", { Repeats: 5 });
  const repJ = L.op("Ops.Trigger.Repeat_v2", { Repeats: 5 });
  L.link(parts, "trigger 0", latMat, "render").link(latMat, "trigger", repI, "Execute").link(repI, "Next", repJ, "Execute");
  L.link(n1, "result", repI, "Repeats").link(n1, "result", repJ, "Repeats");
  const at = (rep: string) => {
    const a = L.op("Ops.Math.Sum");
    L.link(times(L, [rep, "index"], [step, "result"]), "result", a, "number1").link(half, "result", a, "number2");
    return a;
  };
  const ai = at(repI), aj = at(repJ);
  const axes = L.op("Ops.Trigger.Sequence");
  L.link(repJ, "Next", axes, "exe");
  ([["Width", "posY", "posZ"], ["Height", "posX", "posZ"], ["Length", "posX", "posY"]] as const).forEach(([long, p, q], k) => {
    const tr = L.op("Ops.Graphics.Transform");
    const bar = L.op("Ops.Graphics.Meshes.Cube_v2", { Width: 0.012, Height: 0.012, Length: 0.012 });
    for (const dim of ["Width", "Height", "Length"]) L.link(dim === long ? size : line, "Value", bar, dim);
    L.link(axes, `trigger ${k}`, tr, "render").link(ai, "result", tr, p).link(aj, "result", tr, q).link(tr, "trigger", bar, "Render");
  });
  L.part("4 · The glass slabs", `BasicMaterial with the glass texture as texture (colorized by the colour) and as opacity (Luminance): see-through
    glass with solid edges; its alpha is "glass". Repeat_v2 (slabs times) puts slab k at z = (k + 0.5) x size / slabs - size / 2, back to front.
    Its colour: glow x brightness x flare. Brightness: MapRange from 0.2 (the back slab) to 1.3 (the front one); flare: the level mapped to 0.9 .. 2.2
    (above 1 the colour saturates to white, and the glow picks it up). Cube_v2: 0.7 x size wide, 0.85 x size high, 0.02 thin.`);
  const slabMat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: 1, g: 1, b: 1, a: 0.7, colorizeTexture: true, "Alpha Mask Source": "Luminance" });
  L.link(gc, "texture_out", slabMat, "texture").link(gc, "texture_out", slabMat, "textureOpacity").link(glass, "Value", slabMat, "a");
  const rep = L.op("Ops.Trigger.Repeat_v2", { Repeats: 7 });
  L.link(parts, "trigger 1", slabMat, "render").link(slabs, "Value", rep, "Repeats");
  const last = L.op("Ops.Math.Sum", { number2: -1 });
  L.link(slabs, "Value", last, "number1");
  const bright = L.op("Ops.Math.MapRange", { "old min": 0, "new min": 0.2, "new max": 1.3 });
  L.link(rep, "index", bright, "value").link(last, "result", bright, "old max");
  const flare = levelTo(L, level, 0.9, 2.2);
  const shade = times(L, [bright, "result"], [flare, "result"]);
  linkRGB(L, glowRgb.map((c) => [times(L, c, [shade, "result"]), "result"] as [string, string]), slabMat);
  const gap = L.op("Ops.Math.Divide");
  L.link(size, "Value", gap, "number1").link(slabs, "Value", gap, "number2");
  const z = L.op("Ops.Math.Sum");
  const z0 = L.op("Ops.Math.Sum", { number2: 0.5 });
  L.link(rep, "index", z0, "number1").link(times(L, [z0, "result"], [gap, "result"]), "result", z, "number1").link(half, "result", z, "number2");
  const slabT = L.op("Ops.Graphics.Transform");
  const slab = L.op("Ops.Graphics.Meshes.Cube_v2", { Width: 1.1, Height: 1.4, Length: 0.02 });
  L.link(slabMat, "trigger", rep, "Execute").link(rep, "Next", slabT, "render").link(z, "result", slabT, "posZ").link(slabT, "trigger", slab, "Render");
  L.link(times(L, [size, "Value"], 0.7), "result", slab, "Width").link(times(L, [size, "Value"], 0.85), "result", slab, "Height");
  L.part("5 · Fog", "Fog_v4 by the depth (RenderToTexture's textureDepth): from 3 units on towards bg, all of it at 9. Near and far plane as in Perspective.");
  const fogC = L.op(COMPOSE);
  const fog = L.op("Ops.Gl.ImageCompose.Fog_v4", { "Fog Start": 3, "Fog End": 9, "Fog Density": 1, nearplane: 0.1, farplane: 20, "Fog A": 1 });
  linkRGB(L, bgRgb, fog, ["Fog R", "Fog G", "Fog B"]);
  L.link(rtt, "texture", fogC, "Base Texture").link(fogC, "Next", fog, "render").link(rtt, "textureDepth", fog, "Depth Texture");
  L.part("6 · Glow and finish", `A wide glow (lesson 09; the level brightens it), a faint green haze in the middle (a radial Gradient, add), light from the left (Gradient, multiply: full on the left, a third on
    the right), a little chromatic aberration, vignette, grain.`);
  const [small, boost] = glow(L, [fogC, "texture_out"], 5, 1.5);
  const g = levelTo(L, level, 1.5, 2.8);
  L.link(g, "result", boost, "r").link(g, "result", boost, "g").link(g, "result", boost, "b");
  const fin = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: "add" });
  const haze = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "Radial", Pos: 0.4, Amount: 1, "Blend Mode": "add", r: 0.03, g: 0.11, b: 0.09, r2: 0.01, g2: 0.04, b2: 0.035, r3: 0, g3: 0, b3: 0 });
  const light = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "X", Pos: 0.5, Amount: 1, "Blend Mode": "multiply", r: 1, g: 1, b: 1, r2: 0.75, g2: 0.8, b2: 0.8, r3: 0.35, g3: 0.4, b3: 0.42 });
  const ca = L.op("Ops.Gl.ImageCompose.ChromaticAberration_v2", { Pixel: 1.5, Amount: 1 });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.2, Sharp: 0.4, Strength: 0.8, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(fogC, "texture_out", fin, "Base Texture").link(fin, "Next", add, "render").link(small, "texture_out", add, "Image");
  L.link(add, "trigger", haze, "Render").link(haze, "Next", light, "Render").link(light, "Next", ca, "render").link(ca, "trigger", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 3", fogC, "Render").link(seq, "trigger 4", small, "Render").link(seq, "trigger 5", fin, "Render").link(seq, "trigger 6", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

function wormholeOps(): Lesson {
  const L = new Lesson();
  L.intro("16l · Wormhole, 3D from ops", `
    A funnel of light streaks curving away into deep space, seen from inside its mouth: 200 thin rings, one behind the other, flying
    towards you, each showing one row of a noise texture. Row after row the bright grains line up into thousands of fine streaks of every
    length. At the mouth the rings are wider than the picture, further in they shrink fast and their centres drift to the side, so the tube bends away to a light at its far end.
    Each ring is turned a little more than the one before it, so the streaks spiral; ZoomBlur smears everything
    towards the far end, like speed. Copper on one side, blue-white on the other, dust in the dark. Loud = brighter glow.
    ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: loud = a brighter glow.");
  const level = loudness(L, seq);
  L.part("Controls", `rings: how many. speed: rings per second flying towards you. twist: degrees each ring is turned against the one before
    (the spiral). spin: how fast the spiral turns. bend: how far the tube curves away. colA: copper (left), colB: blue-white (right), bg: the background.`);
  const rings = L.number("rings", 200, [40, 300]);
  const speed = L.number("speed", 3, [0, 12]);
  const twist = L.number("twist", 0.3, [0, 3]);
  const spin = L.number("spin", 12, [-60, 60]);
  const bend = L.number("bend", 1, [0, 1.5]);
  const colA = colorVar(L, "colA", [1, 0.42, 0.12]);
  const colB = colorVar(L, "colB", [0.45, 0.75, 1]);
  L.part("Camera", `RenderToTexture (4x MSAA): everything below is drawn into a texture, with its depth (for the fog). Perspective: 60 degrees;
    the camera sits at 0, 0, 2 looking down -Z. No lights: the streaks are light themselves (BasicMaterial, white; the colour comes later).`);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { MSAA: "4x" });
  const persp = L.op("Ops.Gl.Perspective", { "fov y": 60, "frustum near": 0.1, "frustum far": 40 });
  const parts = L.op("Ops.Trigger.Sequence");
  L.link(seq, "trigger 1", rtt, "render").link(rtt, "trigger", persp, "render").link(persp, "trigger", parts, "exe");
  // the tube's path: depth u (0 = at the camera, 1 = the far end) -> position and size, as MathExpressions
  const path = (u: [string, string]) => {
    const expr = (e: string, b?: [string, string]) => {
      const m = L.op("Ops.Math.MathExpression", { Expression: e, A: 0, B: 0 });
      L.link(u[0], u[1], m, "A");
      if (b) L.link(b[0], b[1], m, "B");
      return m;
    };
    return { x: expr("b * 1.0 * (1 - (1 - a) ** 2.5) * (2.6 + 24 * a) * 0.58", [bend, "Value"]), y: expr("b * 0.4 * (1 - (1 - a) ** 2.5) * (2.6 + 24 * a) * 0.58", [bend, "Value"]),
      z: expr("-0.6 - a * 24"), r: expr("(2.6 * exp(-a * 3.5) + 0.03) * (2.6 + 24 * a) * 0.58") };
  };
  L.part("The rings", `Repeat runs its Next "rings" times; index is the ring's number. MathExpression u = (index + 1 - time x speed mod 1) / rings:
    the ring's depth from 0 (at the camera) to 1, every ring moving one place forward per 1 / speed seconds, endlessly.
    From u (four MathExpressions): z = -0.6 - 24 u, one behind the other; the distance to the camera is then 2.6 + 24 u.
    Size and centre are planned as places in the picture (in half picture heights), times that distance x 0.58 (tan 30 degrees), so they land
    there whatever the depth: size 2.6 exp(-3.5 u): the nearest rings are wider than the picture, you are inside the funnel, which then
    narrows; the centre moves from the middle to the upper right, bend x (1 - (1 - u)^2.5): fast at first, then slower, so the tube curves. Turn = u x rings x twist + time x spin.
    a (alpha) = u x 5, at most 1: rings close to the camera fade in.
    Circle_v4: radius 1 (Transform's scale makes the size), innerRadius 0.975 (a thin ring), 360 segments, mapping "round": the texture's
    X goes once around the ring. The texture (2048 x 64): Noise (not animated: one random grey per pixel), Levels keeps only the brightest
    grains. BasicMaterial shows it as colour and as opacity (dark = see-through, discarded); diffuseRepeatY 0.002: each ring shows a single
    row, Tex Offset Y picks it: (index + whole passed rings) / rings x 0.5. So a ring keeps its row while it flies, and the next ring shows
    the next row: a bright grain in row after row is a streak, its length how many rows it lasts.`);
  L.at(1, 0);
  const sc = L.op(COMPOSE, { Size: "Manual", Width: 2048, Height: 64, Wrap: "repeat" });
  const grains = L.op("Ops.Gl.ImageCompose.Noise.Noise_v2", { Animated: false, Amount: 1 });
  const sparse = L.op("Ops.Gl.ImageCompose.Levels_v2", { "In Min": 0.47, Midpoint: 0.4, "In Max": 0.95 });
  L.link(seq, "trigger 0", sc, "Render").link(sc, "Next", grains, "Render").link(grains, "Next", sparse, "Render");
  L.at(0, 0);
  const mat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: 1, g: 1, b: 1, a: 1, diffuseRepeatY: 0.002, "Discard Transparent Pixels": true });
  L.link(sc, "texture_out", mat, "texture").link(sc, "texture_out", mat, "textureOpacity");
  const rep = L.op("Ops.Trigger.Repeat_v2", { Repeats: 200 });
  const t = clockVar(L, speed);
  const u = L.op("Ops.Math.MathExpression", { Expression: "(a + 1 - b % 1) / c", A: 0, B: 0, C: 200 });
  L.link(rep, "index", u, "A").link(t, "result", u, "B").link(rings, "Value", u, "C");
  const p = path([u, "Result"]);
  const turn = L.op("Ops.Math.MathExpression", { Expression: "a * b * c + d", A: 0, B: 200, C: 2.5, D: 0 });
  L.link(u, "Result", turn, "A").link(rings, "Value", turn, "B").link(twist, "Value", turn, "C").link(clockVar(L, spin), "result", turn, "D");
  const fade = L.op("Ops.Math.MathExpression", { Expression: "min(1, a * 5)", A: 0 });
  L.link(u, "Result", fade, "A").link(fade, "Result", mat, "a");
  const row = L.op("Ops.Math.MathExpression", { Expression: "(a + 1 + b - b % 1) / c * 0.5", A: 0, B: 0, C: 200 });
  L.link(rep, "index", row, "A").link(t, "result", row, "B").link(rings, "Value", row, "C").link(row, "Result", mat, "Tex Offset Y");
  const tr = L.op("Ops.Graphics.Transform");
  const ring = L.op(CIRCLE, { radius: 1, innerRadius: 0.975, segments: 360, mapping: "round" });
  L.link(parts, "trigger 0", mat, "render").link(mat, "trigger", rep, "Execute").link(rings, "Value", rep, "Repeats").link(rep, "Next", tr, "render");
  L.link(p.x, "Result", tr, "posX").link(p.y, "Result", tr, "posY").link(p.z, "Result", tr, "posZ").link(p.r, "Result", tr, "scale").link(turn, "Result", tr, "rotZ");
  L.link(tr, "trigger", ring, "render");
  L.part("The light at the end", `The same path at u = 1 (a Number op) places a small sphere at the far end of the tube; the glow below makes it shine.
    Dust: 400 random points in a ball (PointsSphereRandom), drawn as tiny points (PointCloudFromArray, PointMaterial), turning slowly.`);
  const one = L.op("Ops.Number.Number", { value: 1 });
  const e = path([one, "result"]);
  const coreMat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { r: 1, g: 0.95, b: 0.85, a: 1 });
  const coreT = L.op("Ops.Graphics.Transform");
  const core = L.op("Ops.Graphics.Meshes.Sphere_v3", { radius: 0.6 });
  L.link(parts, "trigger 1", coreMat, "render").link(coreMat, "trigger", coreT, "render").link(coreT, "trigger", core, "render");
  L.link(e.x, "Result", coreT, "posX").link(e.y, "Result", coreT, "posY").link(e.z, "Result", coreT, "posZ");
  const dustMat = L.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 3, "Size in Pixels": true, r: 1, g: 0.9, b: 0.8, a: 0.7 });
  const dustT = L.op("Ops.Graphics.Transform", { posZ: -2 });
  const pts = L.op("Ops.Array.PointArray.PointsSphereRandom", { "Amount of points": 400, "Sphere size": 3, "Random seed": 5, "Random distance from sphere": 1 });
  const cloud = L.op("Ops.Gl.Meshes.PointCloudFromArray_v2");
  L.link(parts, "trigger 2", dustMat, "render").link(dustMat, "trigger", dustT, "render").link(dustT, "trigger", cloud, "exe").link(pts, "Array out", cloud, "Array");
  L.link(clock(L, 3), "result", dustT, "rotZ");
  L.part("Fog and colour", `Fog_v4 by depth (textureDepth): the far rings sink into black from 2 units on, all of it at 34. Near and far plane as in Perspective.
    ZoomBlur (Strength 0.18) smears every pixel towards the far end of the tube (X, Y: where it lies in the picture, following bend): speed streaks,
    and the dust becomes little shooting lines. Levels (In Min 0.05) turns the faint haze where many rings overlap back into black; RgbMath x 2.1 brings back the brightness the blur averaged away.
    Then the colour: the streaks are white, Gradient (X, multiply) tints them colA on the left, warm white in the middle, colB on the right.`);
  const fogC = L.op(COMPOSE);
  const fog = L.op("Ops.Gl.ImageCompose.Fog_v4", { "Fog Start": 2, "Fog End": 34, "Fog Density": 1, nearplane: 0.1, farplane: 40, "Fog R": 0, "Fog G": 0, "Fog B": 0, "Fog A": 1 });
  const tintG = L.op("Ops.Gl.ImageCompose.Gradient_v2", { Type: "X", Pos: 0.5, Width: 1, Amount: 1, "Blend Mode": "multiply", r2: 0.95, g2: 0.8, b2: 0.75 });
  linkRGB(L, colA, tintG);
  linkRGB(L, colB, tintG, ["r3", "g3", "b3"]);
  const zoom = L.op("Ops.Gl.ImageCompose.ZoomBlur_v2", { Strength: 0.18, Samples: 30 });
  const lift = L.op("Ops.Gl.ImageCompose.Math.RgbMath", tint([1, 1, 1], 2.1));
  const zx = L.op("Ops.Math.MathExpression", { Expression: "a / 1.78", A: 1 });
  const zy = L.op("Ops.Math.MathExpression", { Expression: "a * 0.4", A: 1 });
  L.link(bend, "Value", zx, "A").link(bend, "Value", zy, "A").link(zx, "Result", zoom, "X").link(zy, "Result", zoom, "Y");
  L.link(rtt, "texture", fogC, "Base Texture").link(fogC, "Next", fog, "render").link(rtt, "textureDepth", fog, "Depth Texture").link(fog, "trigger", zoom, "render");
  const crush = L.op("Ops.Gl.ImageCompose.Levels_v2", { "In Min": 0.05, Midpoint: 0.45, "In Max": 1 });
  L.link(zoom, "trigger", crush, "Render").link(crush, "Next", lift, "Render").link(lift, "trigger", tintG, "Render");
  L.part("Glow and finish", "A wide glow (lesson 09; the level brightens it) added on top, the background \"bg\" behind (lighten), chromatic aberration, vignette, grain.");
  const [small, boost] = glow(L, [fogC, "texture_out"], 5, 1);
  const g = levelTo(L, level, 1, 2.2);
  L.link(g, "result", boost, "r").link(g, "result", boost, "g").link(g, "result", boost, "b");
  const fin = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: "add" });
  const bgT = backdrop(L, [0.01, 0.008, 0.025]);
  const ca = L.op("Ops.Gl.ImageCompose.ChromaticAberration_v2", { Pixel: 1.5, Amount: 1 });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.2, Sharp: 0.4, Strength: 0.8, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(fogC, "texture_out", fin, "Base Texture").link(fin, "Next", add, "render").link(small, "texture_out", add, "Image");
  L.link(add, "trigger", bgT, "render").link(bgT, "trigger", ca, "render").link(ca, "trigger", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 2", fogC, "Render").link(seq, "trigger 3", small, "Render").link(seq, "trigger 4", fin, "Render").link(seq, "trigger 5", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

function logoStreaksOps(): Lesson {
  const L = new Lesson();
  L.intro("16m · Logo warp, 3D from ops", `
    The hyperspace look: the logo glows in the middle, more than a thousand thin light streaks shoot past it towards you. In 3D every streak is a long
    thin box lying along the view (Z); the perspective alone makes them all point out of the centre. One MeshInstancer draws hundreds of them in
    one go; their places come from random arrays. Fog lets them come out of the dark, a strong glow and ZoomBlur make the light.
    ${OPS_NOTE} ${OPS_CONTROLS}`);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The level", "Audio level as in lesson 06: loud = faster flight and more glow.");
  const level = loudness(L, seq);
  L.part("Controls", `speed: flight speed when quiet (units per second; loud is up to 3x). spread: how far from the axis the streaks fly.
    size: the logo's width. streakA: most streaks, streakB: the few warm ones, logoCol: the logo. bg: the background and the fog.`);
  const speed = L.number("speed", 5, [0, 20]);
  const spread = L.number("spread", 2.2, [0.8, 5]);
  const size = L.number("size", 1.8, [0.5, 3]);
  const colA = colorVar(L, "streakA", [0.42, 1, 0.86]);
  const colB = colorVar(L, "streakB", SAND.sand);
  const logoCol = colorVar(L, "logoCol", [0.85, 1, 0.97]);
  const bgRgb = colorVar(L, "bg", [0.004, 0.012, 0.02]);
  L.part("1 · The flight", `Delta of the Timer: the seconds since the last frame (negative: Delta counts old - new). Times the speed (more when loud,
    MapRange: -speed .. -3 x speed) gives the way of this frame; AddUp adds it up every frame. That is the distance flown: speeding up never jumps.
    Modulo 24: the streak field is 24 deep, after 24 it starts over.`);
  const timer = L.op("Ops.Anim.Timer_v2");
  const delta = L.op("Ops.Math.Delta");
  L.link(timer, "Time", delta, "Value");
  const way = times(L, [delta, "Delta"], [levelToVar(L, level, speed, -1, -3), "result"]);
  const flown = L.op("Ops.Math.AddUp");
  const fly = L.op("Ops.Math.Modulo", { number2: 24 });
  L.link(seq, "trigger 1", flown, "Add").link(way, "result", flown, "Number").link(flown, "Result", fly, "number1");
  L.part("2 · Camera", `RenderToTexture (4x MSAA) -> Perspective (60 degrees; near plane 0.6: a streak right in front of the lens is cut away
    instead of filling the frame). The camera is at 0, 0, 2 looking down -Z.`);
  const rtt = L.op("Ops.Gl.RenderToTexture_v3", { MSAA: "4x" });
  const persp = L.op("Ops.Gl.Perspective", { "fov y": 60, "frustum near": 0.6, "frustum far": 60 });
  const scene = L.op("Ops.Trigger.Sequence");
  L.link(seq, "trigger 2", rtt, "render").link(rtt, "trigger", persp, "render").link(persp, "trigger", scene, "exe");
  L.part("3 · The streaks", `Places: PointsSphereRandom (points on a ball of size 1), TransformArray3 squashes Z to 0 and scales X, Y by spread:
    a ring around the axis, few points near the middle. RandomNumbersArray3 (0 .. 1) through a second TransformArray3 (only Z, x 24, -24) gives
    each a depth; ArrayMathArray + adds both. A third random array (0.3 .. 1) scales each streak: thinner, shorter, all a bit different.
    Cube_v2 (0.02 x 0.02 x 2.4, Render Mesh off) is only the shape: MeshInstancer draws it at every place. BasicMaterial: plain light, no shading.
    Repeat (2): the field twice, the second 24 further back; Transform moves both by the flown distance. Two fields: 600 in streakA, 60 in streakB.`);
  const field = (k: number, count: number, rgb: [string, string][]) => {
    L.at(k + 1, 0);
    const mat = L.op("Ops.Gl.Shader.BasicMaterial_v3", { a: 1 });
    linkRGB(L, rgb, mat);
    const rep = L.op("Ops.Trigger.Repeat_v2", { Repeats: 2 });
    const back = times(L, [rep, "index"], -24);
    const z = L.op("Ops.Math.Sum");
    const tr = L.op("Ops.Graphics.Transform");
    const ring = L.op("Ops.Array.PointArray.PointsSphereRandom", { "Amount of points": count, "Sphere size": 1, "Random seed": 11 + k * 7 });
    const flat = L.op("Ops.Array.TransformArray3", { "Scale Z": 0 });
    const depth = L.op("Ops.Array.RandomNumbersArray3_v2", { numValues: count, Min: 0, Max: 1, "random seed": 23 + k * 7 });
    const deep = L.op("Ops.Array.TransformArray3", { "Scale X": 0, "Scale Y": 0, "Scale Z": 24, "Translate Z": -24 });
    const pos = L.op("Ops.Array.ArrayMathArray", { "Math function": "+" });
    const sc = L.op("Ops.Array.RandomNumbersArray3_v2", { numValues: count, Min: 0.3, Max: 1, "random seed": 37 + k * 7 });
    const box = L.op("Ops.Graphics.Meshes.Cube_v2", { "Render Mesh": false, Width: 0.02, Height: 0.02, Length: 2.4 });
    const inst = L.op("Ops.Gl.MeshInstancer_v4");
    L.link(scene, `trigger ${k}`, mat, "render").link(mat, "trigger", flat, "Transform").link(flat, "Next", deep, "Transform").link(deep, "Next", rep, "Execute");
    L.link(ring, "Array out", flat, "Array").link(spread, "Value", flat, "Scale X").link(spread, "Value", flat, "Scale Y").link(depth, "values", deep, "Array");
    L.link(flat, "Result", pos, "array 0").link(deep, "Result", pos, "array 1");
    L.link(fly, "result", z, "number1").link(back, "result", z, "number2");
    L.link(rep, "Next", tr, "render").link(z, "result", tr, "posZ").link(tr, "trigger", box, "Render").link(box, "Next", inst, "exe");
    L.link(box, "geometry", inst, "geom").link(pos, "Array result", inst, "positions").link(sc, "values", inst, "Scale Array");
  };
  field(0, 600, colA);
  field(1, 60, colB);
  L.part("4 · The logo", `Drawn last, in the middle of the scene (z 0, 2 in front of the camera), so streaks fly past it. BasicMaterial in logoCol;
    the logo only gives the shape: textureOpacity with Alpha Mask Source A. Rectangle: width = size, height = size / the logo's Aspect Ratio.
    Transform: the logo swells a little when loud.`);
  L.at(3, 0);
  const logo = logoTexture(L, LOGO, "neoscon.png");
  const pulse = levelTo(L, level, 1, 1.08);
  const lt = L.op("Ops.Graphics.Transform");
  const lm = L.op("Ops.Gl.Shader.BasicMaterial_v3", { a: 1, "Alpha Mask Source": "A" });
  linkRGB(L, logoCol, lm);
  const hgt = L.op("Ops.Math.Divide");
  const rect = L.op(RECT, { width: 1.5, height: 0.48 });
  L.link(scene, "trigger 2", lt, "render").link(pulse, "result", lt, "scale").link(lt, "trigger", lm, "render").link(lm, "trigger", rect, "render");
  L.link(logo, "Texture", lm, "textureOpacity").link(size, "Value", hgt, "number1").link(logo, "Aspect Ratio", hgt, "number2");
  L.link(size, "Value", rect, "width").link(hgt, "result", rect, "height");
  L.part("5 · Fog", "Fog_v4 by depth: far streaks fade into bg, from 2 units on, all of it at 22. Near and far plane as in Perspective (0.6, 60).");
  const fogC = L.op(COMPOSE);
  const fog = L.op("Ops.Gl.ImageCompose.Fog_v4", { "Fog Start": 2, "Fog End": 22, "Fog Density": 1, nearplane: 0.6, farplane: 60, "Fog A": 1 });
  linkRGB(L, bgRgb, fog, ["Fog R", "Fog G", "Fog B"]);
  L.link(rtt, "texture", fogC, "Base Texture").link(fogC, "Next", fog, "render").link(rtt, "textureDepth", fog, "Depth Texture");
  L.part("6 · Glow and finish", `A wide glow (lesson 09; the level brightens it), ZoomBlur on it from the centre: the glow is drawn out into rays along
    the flight. A soft CircleTexture in streakA behind the logo is its light. The background "bg" (lighten), chromatic aberration, vignette, grain.`);
  const [small, boost] = glow(L, [fogC, "texture_out"], 6, 1.3);
  const g = levelTo(L, level, 1.3, 3);
  L.link(g, "result", boost, "r").link(g, "result", boost, "g").link(g, "result", boost, "b");
  const rays = L.op("Ops.Gl.ImageCompose.ZoomBlur_v2", { Strength: 0.3, Samples: 24 });
  L.link(boost, "trigger", rays, "render");
  const fin = L.op(COMPOSE);
  const add = L.op("Ops.Gl.ImageCompose.DrawImage_v3", { amount: 1, blendMode: "add" });
  const core = L.op("Ops.Gl.ImageCompose.CircleTexture_v4", { Size: 0.3, "fade Out": 1, fallOff: "SmoothStep", Amount: 0.22, a: 1, "Blend Mode": "add" });
  linkRGB(L, colA, core);
  const bgT = L.op("Ops.Gl.ImageCompose.Color_v2", { Amount: 1, "Blend Mode": "lighten" });
  linkRGB(L, bgRgb, bgT);
  const ca = L.op("Ops.Gl.ImageCompose.ChromaticAberration_v2", { Pixel: 1, Amount: 1 });
  const vig = L.op("Ops.Gl.ImageCompose.Vignette_v3", { Radius: 0.2, Sharp: 0.4, Strength: 0.8, Aspect: 0.5625 });
  const grain = L.op("Ops.Gl.ImageCompose.Noise.Grain", { Amount: 0.04, Speed: 5, "Blend Mode": "normal" });
  L.link(fogC, "texture_out", fin, "Base Texture").link(fin, "Next", add, "render").link(small, "texture_out", add, "Image");
  L.link(add, "trigger", core, "Render").link(core, "Next", bgT, "render").link(bgT, "trigger", ca, "render").link(ca, "trigger", vig, "Render").link(vig, "Trigger", grain, "Render");
  const full = L.op(FULL);
  L.link(seq, "trigger 3", fogC, "Render").link(seq, "trigger 4", small, "Render").link(seq, "trigger 5", fin, "Render").link(seq, "trigger 6", full, "render").link(fin, "texture_out", full, "Texture");
  return L;
}

// ---- 16n and on: audio looks, one CustomShader each (tools/tutorial-looks/) --------------------------------------

/** does the fragment code declare uniform `name`? (the frame links only those) */
const declares = (frag: string, name: string) => new RegExp(`^\\s*UNI\\s+\\w+\\s+${name}\\s*;`, "m").test(frag);

/** The sound as a look's shaders want it: level, bass, beat and the spectrum, all updated every frame from `trigger`.
 *  Returns the ops and ports to link into the shader. */
function sound(L: Lesson, trigger: [string, string]) {
  const an = audio(L, trigger, { "FFT size": 1024, Smoothing: 0.5 });
  const each = L.seq([an, "Trigger Out"]);
  // the level: lesson 06
  const gain = L.number("gain", 4, [0, 20]);
  const amp = L.op("Ops.Math.Multiply");
  L.link(an, "Average Volume", amp, "number1").link(gain, "Value", amp, "number2");
  const level = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 12, "Dec factor": 1.5 });
  L.link(each, "trigger 0", level, "Update").link(amp, "result", level, "Value");
  // the bass (~100 Hz, 0..1): fast up, down in about 0.3 s
  const bassRaw = L.op("Ops.Array.ArrayGetNumber", { index: 2 });
  const bassNow = L.op("Ops.Math.Divide", { number2: 255 });
  L.link(an, "FFT Array", bassRaw, "array").link(bassRaw, "value", bassNow, "number1");
  const bass = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 5, "Dec factor": 1 });
  L.link(each, "trigger 1", bass, "Update").link(bassNow, "result", bass, "Value");
  // the energy: the level over a longer stretch, rising in ~3 s, falling back in ~8 s (for looks that build up)
  const energy = L.op("Ops.Anim.Smooth", { "Separate inc/dec": true, "Inc factor": 400, "Dec factor": 150 });
  L.link(level, "Next", energy, "Update").link(level, "Result", energy, "Value");
  // the beat: lesson 07 (the bass above its own average + threshold), as an envelope 1 -> 0 in 0.5 s
  const avg = L.op("Ops.Anim.Smooth", { "Inc factor": 30 });
  L.link(each, "trigger 2", avg, "Update").link(bassNow, "result", avg, "Value");
  const threshold = L.number("threshold", 0.12, [0, 0.5]);
  const above = L.op("Ops.Math.Sum");
  const isBeat = L.op("Ops.Math.Compare.GreaterThan");
  const onBeat = L.op("Ops.Boolean.TriggerChangedTrue");
  L.link(avg, "Result", above, "number1").link(threshold, "Value", above, "number2");
  L.link(bassNow, "result", isBeat, "number1").link(above, "result", isBeat, "number2").link(isBeat, "result", onBeat, "Value");
  // SimpleAnim_v2 runs 0 -> 1 in 0.5 s after each reset (and once at the start), then holds 1; beat = 1 - that.
  // (Not start 1, end 0: SimpleAnim reads start and end only when the duration changes or on a reset, so until the
  // first beat it would run its defaults 0 -> 1 and hold 1.)
  const ramp = L.op("Ops.Anim.SimpleAnim_v2", { duration: 0.5, "Wait for Reset": false });
  L.link(each, "trigger 3", ramp, "exe").link(onBeat, "Next", ramp, "reset");
  const beat = L.op("Ops.Math.OneMinus");
  L.link(ramp, "result", beat, "Value");
  // the spectrum as a texture (lesson 08): 512 raw values, scaled in the shader
  const fft = L.op("Ops.Gl.ArrayToTexture_v2", { "Source Structure": "MONO", Size: "Row", Filter: "linear" });
  L.link(an, "FFT Array", fft, "array").link(each, "trigger 4", fft, "Update");
  return { level: [level, "Result"], energy: [energy, "Result"], bass: [bass, "Result"], beat: [beat, "Result"], fft: [fft, "Texture out"] } as Record<string, [string, string]>;
}

/** A look from tools/tutorial-looks as a patch: the sound, the logo and text (if it has a mark), the shader. */
function audioLook(look: Look): Lesson {
  const L = new Lesson();
  L.intro(look.title, look.intro);
  const seq = start(L, { clear: [0, 0, 0] });
  L.part("The sound", `${look.notes.audio}
    AudioAnalyzer_v2 measures the input every frame. level: loudness x gain, smoothed (lesson 06). bass: the band at ~100 Hz.
    beat: 1 when the bass jumps above its own average + threshold (lesson 07), falling to 0 in half a second.
    The spectrum goes to the GPU as a texture (lesson 08). gain and threshold are SEL controls: set them at the sound check.`);
  const inputs = sound(L, [seq, "trigger 0"]);
  if (look.mark) {
    L.part("Logo or text", `Both go into the shader; its switch useText (SEL) picks one. The logo is an image control in SEL (its alpha is the shape),
      the text a text control. FontFile loads the font; TextTexture_v6 draws the text into a texture when it is triggered.`);
    const file = look.mark.logo === "neoscon" ? [LOGO, "neoscon.png"] : [SANDSTORM, "sandstorm.png"];
    const logo = logoTexture(L, file[0], file[1]);
    L.files.push([FONT, "SourceCodePro-Bold.otf"]);
    L.op("Ops.Html.FontFile_v2", { file: "SourceCodePro-Bold.otf", family: "SourceCodePro" });
    const text = L.text("text", look.mark.text);
    const tt = L.op("Ops.Gl.Textures.TextTexture_v6", { "Draw Mesh": false, font: "SourceCodePro", weight: "bold", fontSize: 240, align: "center", "background A": 0, filter: "mipmap" });
    L.link(text, "Value", tt, "text").link(seq, "trigger 1", tt, "Render");
    inputs.logo = [logo, "Texture"];
    inputs.logoAspect = [logo, "Aspect Ratio"];
    inputs.textTex = [tt, "texture"];
    inputs.textAspect = [tt, "Aspect"];
  }
  for (const [name, file] of Object.entries(look.images ?? {})) {
    const tex = logoTexture(L, join(root, "tools/tutorial-looks/assets", file), file);
    inputs[name] = [tex, "Texture"];
    inputs[`${name}Aspect`] = [tex, "Aspect Ratio"];
  }
  L.part("The shader", look.notes.shader);
  const info = L.op("Ops.Gl.CanvasInfo");
  const timer = L.op("Ops.Anim.Timer_v2");
  const sh = L.op("Ops.Gl.Shader.CustomShader_v2", { "Fragment Code": look.frag, ...look.values });
  const full = L.op(FULL);
  L.link(seq, "trigger 2", sh, "render").link(sh, "trigger", full, "render");
  inputs.time = [timer, "Time"];
  inputs.aspect = [info, "Aspect Ratio"];
  for (const [name, [op, port]] of Object.entries(inputs)) if (declares(look.frag, name)) L.link(op, port, sh, name);
  return L;
}

// ---- the show --------------------------------------------------------------------------------------------------

type Chapter = [string, string, [string, () => Lesson][], boolean?];
const LESSONS: Chapter[] = [
  ["1 Basics", "1-basics", [["01-first-shape", firstShape], ["02-time", time], ["03-texture-layers", textureStack]]],
  ["2 Slow & fast", "2-dynamics", [["04-slow-background", slowBackground], ["05-fast-hits", fastHits]]],
  ["3 Audio", "3-audio", [["06-audio-level", audioLevel], ["07-bass-and-beat", bassAndBeat], ["08-spectrum-shader", spectrumShader]]],
  ["4 Rooms & walls", "4-rooms", [["09-dark-room", darkRoom], ["10-led-wall", ledWall]]],
  ["5 Keys", "5-keys", [["11-lt-lower-third", lowerThird], ["12-key-logo-bug", logoBug]], true],
  ["6 GPU, not CPU", "6-gpu", [["13a-many-cpu", manyCpu], ["13b-many-instanced", manyInstanced], ["13c-many-shader", manyShader]]],
  ["7 Playing with logos", "7-logos", [["14a-logo-dots", logoDots], ["14b-logo-light", logoLight], ["key-14c-logo-dissolve", logoDissolve], ["key-14d-logo-morph", logoMorph]], true],
];

// the groups of shows/showcase made here (the others are patches of their own: tools/neoscon-show.ts, bauchbinde-show.ts)
const SHOWCASE: Chapter[] = [
  ["Brand", "brand", [["15a-neos-mosaic", neosMosaic], ["15b-sandstorm-hits", sandstormHits], ["15c-sandstorm-dunes", sandstormDunes], ["15d-glow-columns", glowColumns], ["15e-tile-floor", tileFloor]]],
  ["Looks", "looks", [["16a-iris", iris], ["16a2-iris-ops", irisOps], ["16b-warp", warp], ["16c-contours", contours], ["16c2-contours-ops", contoursOps], ["16d-ring-tunnel", tunnel], ["16d2-ring-tunnel-ops", tunnelOps], ["16e-halftone-logo", halftone], ["16f-burst", burst], ["16g-logo-rays", logoRays], ["16g2-logo-rays-ops", logoRaysOps], ["16h-logo-embers", logoEmbers], ["16i-blobs", blobs], ["16i2-blobs-ops", blobsOps], ["16j-cells", cells], ["16j2-cells-ops", cellsOps], ["16k-glass-cubes", glassCubesOps], ["16l-wormhole", wormholeOps], ["16m-logo-streaks", logoStreaksOps],
    ...LOOKS.map((look) => [look.name, () => audioLook(look)] as [string, () => Lesson])]],
];

// the lessons whose role is key (the rest are backgrounds), in a new state.json
const KEYS = ["11-lt-lower-third", "12-key-logo-bug", "key-14c-logo-dissolve", "key-14d-logo-morph"];

const SHOW = {
  frameRate: 50,
  reference: "STAGE",
  alwaysOnTop: false,
  mes: [
    { name: "STAGE", width: 1920, height: 1080, dsks: 2, window: { display: 1, fullscreen: true } },
    // an LED wall of three panels of 256 x 256; without a third display it opens as a normal window
    { name: "LED", width: 768, height: 256, window: { display: 2, fullscreen: true } },
  ],
};

/** Writes the chapters into the show folder `show`. Its other folders, its show.json (the operator's outputs) and
 *  state.json stay. */
function writeShow(show: string, chapters: Chapter[]): void {
  // kept: the pictures on the control page's buttons
  const shots = chapters.flatMap(([, folder, lessons]) => lessons.flatMap(([name]) => ["thumbnail.jpg", "thumbnail.png"].map((f) => join(show, folder, name, f))))
    .filter((f) => existsSync(f)).map((f) => [f, readFileSync(f)] as const);
  if (!only) for (const [, folder] of chapters) rmSync(join(show, folder), { recursive: true, force: true });
  let n = 0;
  for (const [, folder, lessons] of chapters) {
    for (const [name, make] of lessons) {
      if (only && !only.includes(name)) continue;
      const L = make();
      const dir = join(show, folder, name);
      mkdirSync(dir, { recursive: true });
      for (const [from, to] of L.files) copyFileSync(from, join(dir, to));
      writeFileSync(join(dir, "patch.json"), JSON.stringify(L.json(), null, 1) + "\n");
      n++;
    }
  }
  if (!n) return;
  if (!only) for (const [f, data] of shots) writeFileSync(f, data);
  if (!existsSync(join(show, "show.json"))) {
    const groups = chapters.map(([name, folder, , restart]) => (restart ? { name, folder, autoRestart: true } : { name, folder }));
    writeFileSync(join(show, "show.json"), JSON.stringify({ ...SHOW, groups }, null, 2) + "\n");
  }
  if (!existsSync(join(show, "state.json"))) {
    const roles = chapters.flatMap(([, folder, lessons]) => lessons.filter(([name]) => KEYS.includes(name)).map(([name]) => [`${folder}/${name}`, "key"]));
    writeFileSync(join(show, "state.json"), JSON.stringify({ version: 3, roles: Object.fromEntries(roles) }, null, 2) + "\n");
  }
  console.log(`wrote ${n} patches to ${show}`);
}

writeShow(join(out, "tutorial/show"), LESSONS);
writeShow(join(out, "shows/showcase"), SHOWCASE);
