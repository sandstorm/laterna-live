// 16v Light lines: countless thin glowing lines stream in from the left and right and pinch together into a bright
// band through the middle, an hourglass seen from the side. After the Blender 4.x splash. One CustomShader, 2D:
// no line is drawn one by one; each pixel works out which line it is near (a few layers of lines).
import { AUDIO_HEAD, LOOK_GLSL, type Look, vec3 } from "./look.ts";

const FRAG = AUDIO_HEAD + `UNI float lines;  // range 20 140
UNI float pinch;  // range 0.005 0.2
UNI float spread; // range 0.3 1.5
UNI float speed;  // range 0 2
UNI float glow;   // range 0 2
UNI vec3 colA;    // color
UNI vec3 colB;    // color
UNI vec3 colC;    // color
UNI vec3 bg;      // color
` + LOOK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The idea. Every line follows the same rule: y = (its number / lines) x halfWidth(x). halfWidth is small in the
// middle (pinch) and large at the left and right edges (spread), so the lines fan out towards the edges and squeeze
// together in the middle: the hourglass. To draw them we turn the rule round: for a pixel at (x, y),
// o = y / halfWidth(x) x lines says which line number would pass through it. The nearest whole numbers are the
// nearest lines; how far o is from them is how far the pixel is from those lines. No loop over hundreds of lines.
// In the middle the lines are closer together than a pixel, so they melt into one bright band by themselves.
// Several layers with different bends, counts and colours lie on top: the lines cross, and the pattern hides.
// ---------------------------------------------------------------------------------------------------------------

float pinchW;   // the band's half-width in the middle (pinch, squeezed by the bass, breathing slowly)
float flow;     // how fast light runs along the lines (speed, faster when loud)

// the colour of a line from its random value h: mostly green, some cyan and deep blue, a few yellow and orange-red
vec3 lineColour(float h)
{
    if (h < 0.45) return colA;                                   // green
    if (h < 0.62) return mix(colA, colB, 0.5) * 1.1;             // cyan between green and blue
    if (h < 0.78) return colB;                                   // deep blue
    if (h < 0.9) return colC;                                    // yellow
    return mix(colC, vec3(1.0, 0.25, 0.12), 0.65);               // orange-red
}

// One layer of lines. xn: -1 (left edge) .. 1 (right edge); k: how the bundle opens (bigger = stays narrow longer,
// then fans out fast); N: how many lines across the half-width; seed: the layer's own randomness; lv: the level.
vec3 layer(vec2 p, float xn, float k, float N, float seed, float lv)
{
    float ax = abs(xn);
    float w = mix(pinchW, spread, pow(ax, k));                   // the bundle's half-width here
    // how fast w changes with x (for the line's slope below); 0.5 * aspect = frame units per xn unit
    float dw = (spread - pinchW) * k * pow(max(ax, 1e-3), k - 1.0) / (0.5 * aspect);
    // the bundle's middle bends a little, slowly, its own way per layer
    float cy = 0.035 * sin(xn * 1.7 + seed * 3.0 + time * 0.13) * (0.4 + ax);
    float o = (p.y - cy) / w * N;                                // the line number at this pixel (not whole: between lines)
    float o0 = floor(o + 0.5);
    vec3 acc = vec3(0.0);
    // the line at o0 and its neighbours: each line is pushed a little off its place (randomly, by a slow wave and
    // by its own band of the spectrum), so the nearest line may be one number away
    for (int j = -1; j <= 1; j++) {
        float id = o0 + float(j);
        float h = hash(vec2(id, seed));
        float h2 = hash(vec2(id, seed + 7.3));
        float f = clamp(abs(id) / N, 0.0, 1.0);                 // the middle lines are the low frequencies, outer ones high
        float sp = spectrum(f * 0.8);
        float off = (h - 0.5) * 0.4
                  + 0.25 * sin(xn * (2.0 + 3.0 * h2) + h * 20.0 + time * 0.35)   // the line waves slowly
                  + 0.35 * sp * sign(id + 0.5);                                  // its band pushes it outwards
        float slope = (id + off) / N * dw * sign(xn);
        float d = abs(o - id - off) * w / N / sqrt(1.0 + slope * slope);         // distance to the line, frame heights
        // a sharp core (about a pixel at 1080p) and a soft halo (glow)
        float lightL = exp(-pow(d / 0.0011, 2.0)) + 0.18 * glow * exp(-d / 0.004);
        // light running along the line: from both edges in towards the middle, each line at its own pace
        float q = fract(ax * (0.6 + 0.6 * h2) + time * flow * (0.2 + 0.4 * h2) + h * 9.0);
        float run = pow(q, 6.0) * 2.5;
        float b = (0.2 + 0.8 * h2 * h2) * (0.7 + 1.5 * sp) * (0.5 + run);
        b *= step(0.25, hash(vec2(id, seed + 3.1)));                 // some numbers have no line: gaps, less regular
        b *= smoothstep(1.5, 0.7, abs(id) / N);                     // the outermost lines fade out
        acc += lineColour(h) * lightL * b;
    }
    return acc;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float xn = p.x / (0.5 * aspect);                             // -1 left edge .. 1 right edge
    float lv = clamp(level, 0.0, 1.5);

    // the audio: the bass squeezes the pinch, the level makes the light run faster and brighter
    pinchW = pinch * (1.0 + 0.2 * sin(time * 0.4)) * (1.0 - 0.45 * clamp(bass, 0.0, 1.0));
    flow = speed * (1.0 + 1.5 * lv);
    float N = floor(lines);

    // four layers: different bends (k), counts and seeds, so the lines cross and the pattern never repeats
    vec3 col = layer(p, xn, 1.6, N, 1.0, lv)
             + layer(p, xn, 2.3, floor(N * 0.8), 2.0, lv) * 0.9
             + layer(p, xn, 1.2, floor(N * 0.6), 3.0, lv) * 0.7
             + layer(p, xn, 3.0, floor(N * 0.5), 4.0, lv) * 0.8;
    col *= 0.8 + 0.9 * lv;

    // the bloom of the bunched band in the middle: bright where the bundle is narrow, soft in y.
    // The beat flashes only this band (a partial flash, not the whole screen).
    float w = mix(pinchW, spread, pow(abs(xn), 1.6));
    float band = exp(-pow(p.y / (w * 0.9 + 0.02), 2.0)) * exp(-abs(xn) * 2.2);
    col += mix(colA, vec3(0.9, 1.0, 0.85), 0.4) * band * (0.22 * glow + 0.5 * beat + 0.25 * lv);

    col = 1.0 - exp(-col * 1.2);                                 // soft tone map: the band glows instead of clipping
    col = bg + col;
    col += (hash(tc * 1213.0 + fract(time * 7.0)) - 0.5) * 0.025; // a little extra fine grain
    outColor = vec4(finish(col, p, 0.5), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16v-light-lines",
  title: "16v · Light lines",
  intro: `After the Blender 4.x splash: countless thin lines of light stream in from the left and right and pinch together into one bright band through the middle, an hourglass seen from the side.
    Mostly green, with cyan, deep blue, yellow and orange-red lines mixed in. Light runs along the lines towards the middle; the pinch breathes slowly.
    Loud = faster and brighter; the kick squeezes the pinch and the beat flashes the middle band.`,
  frag: FRAG,
  values: { lines: 80, pinch: 0.035, spread: 0.85, speed: 0.6, glow: 1, ...vec3("colA", [0.25, 0.95, 0.35]), ...vec3("colB", [0.1, 0.25, 1.0]), ...vec3("colC", [1.0, 0.82, 0.25]), ...vec3("bg", [0.006, 0.02, 0.012]) },
  notes: {
    audio: "The bass squeezes the pinch, the beat flashes the bright band in the middle (only the band), the level speeds up and brightens the light on the lines. Each line has its own band of the spectrum (middle lines low, outer lines high): it pushes the line outwards and brightens it.",
    shader: `Open Fragment Code. layer() draws one layer of lines: it turns the pixel's height into a line number (o) and measures the distance to the nearest lines; lineColour() gives each line its colour.
      main() adds four layers with different bends and counts and the bloom of the middle band. pinch = the band's width in the middle, spread = the width at the edges, lines = lines per layer.
      Cost: 4 layers x 3 lines per pixel, no loops over the lines themselves: cheap.`,
  },
  still: 90,
}];
