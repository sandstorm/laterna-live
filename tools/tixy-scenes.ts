// The tixy scenes of shows/showcase (group led-tixy; tools/neoscon-show.ts writes them). The idea is tixy.land's: a grid
// of dots and one short formula f(p, t) that gives every dot a value from -1 to 1. Its size is the dot's size, its sign
// picks the colour. All scenes share the drawing (HEAD, MAIN); a scene is only its formula, its colours and its grid.
//
// p is the dot's place in pixels of a wall 256 px high ((0,0) bottom left, W = its width), t the time in beats: a scene
// looks the same on the LED wall and on a big screen, and moves with bpm. P is the control param1.

type RGB = [number, number, number];
export type Tixy = {
  /** the number and name of the scene's folder: "03-tixy-wave-bottom-top" */
  n: number;
  name: string;
  /** GLSL: the body of float f(vec2 p, float t) */
  formula: string;
  color1: RGB;
  color2: RGB;
  /** rows of dots (the LED wall has 256 px: 32 rows are dots of 8 px) */
  rows?: number;
  /** 0: round dots, 1: squares */
  square?: number;
};

const HEAD = `IN vec2 texCoord;
UNI float resX; // hidden
UNI float resY; // hidden
UNI float time; // hidden
UNI float bpm; // range 20 180
UNI float param1; // range 0 4
UNI float rows; // range 8 64
UNI float square; // range 0 1
UNI float glow; // range 0 2
UNI vec3 color1; // color
UNI vec3 color2; // color
UNI sampler2D iChannel0;
UNI float beat; // hidden: 1 on a beat, falling to 0
UNI float shade1Sensitivity; // range 0 1
UNI float shade2Sensitivity; // range 0 1
{{MODULES_HEAD}}

#define PI 3.14159265
#define P param1

float W; // the wall's width in its pixels (it is 256 high)

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
// the sound at x: 0 = low, 1 = high notes; 0..1
float spectrum(float x) { return clamp((texture(iChannel0, vec2(pow(clamp(x, 0.0, 1.0), 1.7) * 0.6 + 0.004, 0.25)).r - 0.15) / 0.75, 0.0, 1.0); }
`;

const MAIN = `
void main()
{
    W = 256.0 * resX / resY;
    float t = time * bpm / 60.0;
    vec2 p = texCoord * vec2(W, 256.0);
    float size = 256.0 / max(rows, 1.0);
    vec2 cell = floor(p / size);
    vec2 q = p / size - cell - 0.5;              // in the dot's own square, -0.5..0.5

    // the sound: the bass lifts color1, a beat color2, and makes every dot jump a little
    float bass = clamp((texture(iChannel0, vec2(2.5 / 512.0, 0.25)).r - 0.3) / 0.6, 0.0, 1.0);
    vec3 c1 = color1 * (1.0 - shade1Sensitivity * (1.0 - bass));
    vec3 c2 = color2 * (1.0 - shade2Sensitivity * (1.0 - beat));

    float v = clamp(f((cell + 0.5) * size, t), -1.0, 1.0);
    float m = abs(v);
    vec3 tint = v >= 0.0 ? c1 : c2;
    // the dot: its size is the value; a rounded square between circle (square 0) and tile (square 1)
    float r = 0.46 * sqrt(m) * (0.88 + 0.12 * beat);
    float corner = r * (1.0 - 0.85 * square);
    vec2 d = abs(q) - (r - corner);
    float dist = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - corner;
    float aa = 256.0 / resY / size;               // one pixel of the output
    float mask = 1.0 - smoothstep(-0.5 * aa, 0.5 * aa, dist);
    // big dots are bright and get a hot core, small ones sink into the dark
    vec3 lit = tint * (0.3 + 0.8 * m);
    lit += (0.35 * smoothstep(0.7, 1.0, m) * exp(-dot(q, q) * 14.0)) * (tint + 0.35);
    vec3 col = lit * mask;
    // the light between the dots: the same formula, smooth, faint
    float s = clamp(f(p, t), -1.0, 1.0);
    col += (s >= 0.0 ? c1 : c2) * s * s * 0.16 * glow * (1.0 - mask);
    {{MODULE_COLOR}}
    outColor = vec4(col, 1.0);
}
`;

const CYAN: RGB = [0.37, 0.8, 0.96], BLUE: RGB = [0.12, 0.2, 0.95], VIOLET: RGB = [0.5, 0.22, 0.95], PINK: RGB = [1, 0.2, 0.5];
const AMBER: RGB = [1, 0.62, 0.15], CORAL: RGB = [0.95, 0.35, 0.28], MINT: RGB = [0.3, 0.95, 0.68], PETROL: RGB = [0.1, 0.42, 0.62];

export const TIXY: Tixy[] = [
  // two sources of circles crossing each other; P: how close the rings are
  { n: 1, name: "test-circles", color1: CYAN, color2: VIOLET, formula: `
    vec2 c = vec2(W * 0.5, 128.0);
    vec2 a = c + vec2(W * 0.24 * sin(t * 0.21), 60.0 * cos(t * 0.17));
    vec2 b = c - vec2(W * 0.24 * sin(t * 0.21), 60.0 * cos(t * 0.13));
    float k = 0.06 + 0.04 * P;
    float da = length(p - a), db = length(p - b);
    float rings = sin(da * k - t * PI * 0.5) * exp(-da / 260.0) + sin(db * k - t * PI * 0.5) * exp(-db / 260.0);
    return rings * 1.1;` },
  // blocks of three sizes, each turning to a new value on the beat; P: how many are lit
  { n: 2, name: "random", color1: AMBER, color2: PINK, square: 1, formula: `
    float s = 64.0;
    vec2 b = floor(p / s);
    if (hash(b + 3.7) > 0.35) { s = 32.0; b = floor(p / s) + 100.0; }
    if (hash(b + 9.1) > 0.6) { s = 16.0; b = floor(p / s) + 300.0; }
    float at = t * 0.5 + hash(b + 5.3);           // the blocks do not all turn at once
    float k = floor(at);
    float v = mix(hash(b + k * 17.0), hash(b + (k + 1.0) * 17.0), smoothstep(0.75, 1.0, fract(at))) * 2.0 - 1.0;
    float on = smoothstep(0.75 - 0.35 * P, 1.0, abs(v));
    return sign(v) * (0.12 + 0.88 * on);` },
  // wave fronts rising from the bottom, bent and overtaking each other; P: how much they bend
  { n: 3, name: "wave-bottom-top", color1: MINT, color2: BLUE, formula: `
    float bend = P * (22.0 * sin(p.x / 70.0 + t * 0.35) + 10.0 * sin(p.x / 27.0 - t * 0.6));
    float front = fract((p.y + bend) / 170.0 - t * 0.25);
    float second = fract((p.y - bend * 0.7) / 120.0 - t * 0.4 + 0.5);
    // a sharp bright edge on top, a long tail below it
    float v = pow(front, 3.0) * smoothstep(1.0, 0.93, front);
    float w = pow(second, 5.0) * smoothstep(1.0, 0.93, second);
    return v > w * 0.8 ? v * 1.2 : -w;` },
  // one sine across the wall, breathing up and down, with echoes on both sides; P: how high it swings
  { n: 4, name: "sine-pulsating", color1: PINK, color2: BLUE, formula: `
    float swing = 0.35 + 0.65 * abs(sin(t * PI * 0.25));
    float y = 128.0 + 72.0 * P * swing * sin(p.x / 62.0 + t * 0.4) * sin(p.x / 190.0 - t * 0.15 + 1.0);
    float d = (p.y - y) / 26.0;
    float line = exp(-d * d * 2.2);
    float echo = cos(abs(d) * 2.6 - t * PI) * exp(-abs(d) * 0.42) * smoothstep(0.6, 1.6, abs(d));
    return line > 0.12 ? line : -min(max(echo, 0.0) * 1.7, 1.0);` },
  // tangent curves shooting up through the wall one after another; P: how steep
  { n: 5, name: "sine-pulsating-tan", color1: AMBER, color2: VIOLET, formula: `
    float v = 0.0, w = 0.0;
    for (int i = 0; i < 4; i++)
    {
        float k = float(i);
        float y = 128.0 + 42.0 * P * tan(p.x / 150.0 - t * 0.35 + k * PI / 4.0);
        float slope = 42.0 * P / 150.0 * (1.0 + pow((y - 128.0) / max(42.0 * P, 1.0), 2.0));
        float d = abs(p.y - y) / sqrt(1.0 + slope * slope) / 11.0;    // across the curve, so steep parts stay as thin
        float line = exp(-d * d) + 0.22 * exp(-d * 0.5);
        if (i % 2 == 0) v += line; else w += line;
    }
    return v >= w ? v : -w;` },
  // columns like a sound meter: the spectrum on top of a slow sine; the top block in the second colour; P: the sine
  { n: 6, name: "sine-pulsating-block", color1: CYAN, color2: PINK, square: 1, formula: `
    float col = floor(p.x / 16.0);
    float mid = abs((col + 0.5) * 16.0 / W * 2.0 - 1.0);              // the low notes in the middle
    float idle = 0.5 + 0.5 * sin(col * 0.55 + t * PI * 0.5) * sin(col * 0.21 - t * 0.7);
    float h = 256.0 * (0.06 + 0.42 * P * idle * (1.0 - 0.5 * mid) + 0.5 * spectrum(mid));
    if (fract(p.x / 16.0) > 0.98) return 0.0;
    if (p.y > h) return p.y < h + 16.0 ? -1.0 : 0.02;
    return 0.25 + 0.75 * p.y / h;` },
  // big tiles, each with stripes of its own direction, turning by a quarter on the beat; P: stripes per tile
  { n: 7, name: "sine-pulsating-block-2", color1: CORAL, color2: PETROL, formula: `
    vec2 b = floor(p / 64.0);
    vec2 q = p / 64.0 - b - 0.5;
    float at = t * 0.25 + hash(b) * 0.9;
    float turn = (floor(at) + smoothstep(0.7, 1.0, fract(at)) + floor(hash(b + 4.0) * 4.0)) * PI * 0.5 + PI * 0.25;
    float along = dot(q, vec2(cos(turn), sin(turn)));
    return sin(along * (4.0 + 6.0 * P) - t * PI * 0.5) * (1.0 - 0.7 * smoothstep(0.3, 0.7, length(q)));` },
  // Sierpinski's triangles from the bits of the dot's place, wandering sideways; P: how fast
  { n: 8, name: "sierpinski", color1: MINT, color2: VIOLET, rows: 64, square: 1, formula: `
    int x = int(p.x / 4.0) + int(t * 2.0 * P), y = int(p.y / 4.0);
    int bits = x & y & 63;
    int n = 0;
    for (int i = 0; i < 6; i++) n += (bits >> i) & 1;
    float sweep = 0.5 + 0.5 * sin((p.x + p.y) / 60.0 - t * PI * 0.5);
    return n == 0 ? 0.35 + 0.65 * sweep : n == 1 ? -0.55 * (1.0 - sweep) - 0.05 : 0.0;` },
  // soft bodies growing into each other; P: how much they bend
  { n: 9, name: "organic-blob", color1: CORAL, color2: AMBER, formula: `
    float v = sin(p.x / 44.0 + 1.3 * P * sin(p.y / 34.0 + t * 0.5)) * cos(p.y / 50.0 + 1.3 * P * cos(p.x / 46.0 + t * 0.35));
    return sign(v) * smoothstep(0.08, 0.85, abs(v));` },
  // a noise-like flow: sines bending sines; P: how wild
  { n: 10, name: "turbulence", color1: BLUE, color2: CYAN, formula: `
    vec2 q = p / 58.0;
    for (int i = 1; i < 4; i++)
    {
        float k = float(i);
        q += P * 0.55 / k * vec2(sin(q.y * k * 1.7 + t * 0.45 + k), cos(q.x * k * 1.5 - t * 0.35 + k * 2.0));
    }
    float v = sin(q.x * 1.6 + q.y) * cos(q.y * 1.3 - t * 0.2);
    return v > 0.0 ? pow(v, 1.4) : -pow(-v, 2.2);` },
  // drops: one a beat at a random place, their rings crossing; P: how wide the rings are
  { n: 11, name: "ripples", color1: CYAN, color2: VIOLET, formula: `
    float v = 0.0;
    for (int i = 0; i < 6; i++)
    {
        float k = floor(t) - float(i), age = t - k;
        vec2 at = vec2(hash(vec2(k, 1.0)) * W, 40.0 + 176.0 * hash(vec2(k, 2.0)));
        float d = length(p - at), w = 16.0 + 14.0 * P;
        float front = (d - age * 62.0) / w;
        v += cos(front * 3.2) * exp(-front * front * 0.8) * exp(-age * 0.42) * 1.25;
    }
    return v;` },
];

export function tixyFrag(scene: Tixy): string {
  return `${HEAD}
float f(vec2 p, float t)
{${scene.formula}
}
${MAIN}`;
}

/** the shader's start values */
export function tixyValues(s: Tixy, bpm: number): Record<string, number> {
  const [r, g] = [s.color1, s.color2];
  return {
    bpm, param1: 1, rows: s.rows ?? 32, square: s.square ?? 0, glow: 1,
    "color1 X": r[0], "color1 Y": r[1], "color1 Z": r[2], "color2 X": g[0], "color2 Y": g[1], "color2 Z": g[2],
    shade1Sensitivity: 0.25, shade2Sensitivity: 0.25,
  };
}
