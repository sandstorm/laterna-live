// 16v Light lines: countless thin glowing lines pinch together into bright waists, hourglass after hourglass, and the
// camera flies along them. After the Blender 4.x splash. The music builds it up: loud passages grow lines, layers and
// light; quiet ones let it fall back to a few calm lines. One CustomShader, 2D with a 3D camera: no line is drawn one
// by one; each pixel works out which line it is near, on a few planes of lines at different depths.
import { AUDIO_HEAD, LOOK_GLSL, type Look, vec3 } from "./look.ts";

const FRAG = AUDIO_HEAD + `UNI float lines;  // range 20 140
UNI float pinch;  // range 0.005 0.2
UNI float spread; // range 0.3 1.5
UNI float speed;  // range 0 2
UNI float angle;  // range 0 1.2
UNI float build;  // range 0 1
UNI float glow;   // range 0 2
UNI vec3 colA;    // color
UNI vec3 colB;    // color
UNI vec3 colC;    // color
UNI vec3 bg;      // color
` + LOOK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The idea. Every line follows the same rule: y = (its number / lines) x halfWidth(x). halfWidth is small at a
// waist (pinch) and large between two waists (spread), so the lines squeeze together and fan out again: hourglass
// after hourglass along x, forever. To draw them we turn the rule round: for a point at (x, y),
// o = y / halfWidth(x) x lines says which line number would pass through it. The nearest whole numbers are the
// nearest lines; how far o is from them is how far the point is from those lines. No loop over hundreds of lines.
//
// The lines lie on flat planes (layers) at different depths in front of a camera. For each pixel we shoot a ray from
// the camera and see where it hits each plane: that gives the (x, y) to test. The camera moves along x (fly along),
// so near planes stream past faster than far ones (parallax). angle turns the camera to look down the bundle: the
// waists then come towards you out of the distance.
//
// The build-up. A shader forgets everything between frames, so the build state is worked out from "energy",
// the level over a longer stretch (the frame smooths it: up in ~3 s, back down in ~8 s): B = 0 calm .. 1 full. A loud
// passage has to last a few seconds to build it all, and a short pause does not tear it down. Every line has a random threshold; when B passes it, the line
// grows out of its waist along its length. Higher B also fades in more layers, widens the bundle and speeds the light.
// ---------------------------------------------------------------------------------------------------------------

float B;        // the build: 0 sparse and calm .. 1 everything (energy, at least the build control)
float pinchW;   // the half-width at a waist (pinch, squeezed by the bass)
float spreadW;  // the half-width between waists (spread, a little wider when built up)
float flow;     // how fast light runs along the lines
const float L = 3.6;   // the distance between two waists, in plane units (one screen width at depth 1)

// the colour of a line from its random value h: mostly green, some cyan and deep blue, a few yellow and orange-red
vec3 lineColour(float h)
{
    if (h < 0.45) return colA;                                   // green
    if (h < 0.62) return mix(colA, colB, 0.5) * 1.1;             // cyan between green and blue
    if (h < 0.78) return colB;                                   // deep blue
    if (h < 0.9) return colC;                                    // yellow
    return mix(colC, vec3(1.0, 0.25, 0.12), 0.65);               // orange-red
}

// One layer of lines on its plane. x, y: where the ray hits the plane; t: how far away that is (a plane unit there is
// 1/t of the screen's height); k: how the bundle opens (bigger = stays narrow longer); N: lines across the
// half-width; seed: the layer's own randomness.
vec3 layer(float x, float y, float t, float k, float N, float seed)
{
    // u: 0 at a waist .. 1 halfway to the next. sin^2 makes the widest point round, so two hourglasses join smoothly.
    float s = sin(3.14159 * x / L);
    float s2 = s * s;
    float u = abs(fract(x / L + 0.5) - 0.5) * 2.0;
    float g = pow(s2, 0.5 * k);
    float w = mix(pinchW, spreadW, g);                           // the bundle's half-width here
    // how fast w changes with x (for the line's slope below)
    float dw = (spreadW - pinchW) * 0.5 * k * pow(max(s2, 1e-4), 0.5 * k - 0.5) * sign(s)
             * cos(3.14159 * x / L) * 3.14159 / L;
    // the bundle's middle bends a little, slowly, its own way per layer
    float cy = 0.035 * sin(x * 0.9 + seed * 3.0 + time * 0.13) * (0.4 + g);
    float o = (y - cy) / w * N;                                  // the line number at this point (between lines)
    float o0 = floor(o + 0.5);
    float spacing = w / N / t;                                   // the gap between two lines, on screen

    float reachAll = 0.42 + 0.75 * B;                             // the more built up, the more lines and the longer
    vec3 acc = vec3(0.0);
    // the line at o0 and its neighbours: each line is pushed a little off its place (randomly, by a slow wave and
    // by its own band of the spectrum), so the nearest line may be one number away
    for (int j = -1; j <= 1; j++) {
        float id = o0 + float(j);
        float h = hash(vec2(id, seed));
        float h2 = hash(vec2(id, seed + 7.3));
        float h3 = hash(vec2(id, seed + 3.1));                   // the line's build threshold
        float f = clamp(abs(id) / N, 0.0, 1.0);                 // the middle lines are the low frequencies, outer ones high
        float sp = spectrum(f * 0.8);
        float off = (h - 0.5) * 0.4
                  + 0.25 * sin(x * (1.1 + 1.7 * h2) + h * 20.0 + time * 0.35)    // the line waves slowly
                  + 0.35 * sp * sign(id + 0.5);                                  // its band pushes it outwards
        float slope = (id + off) / N * dw;
        float d = abs(o - id - off) * w / N / sqrt(1.0 + slope * slope) / t;   // distance to the line, on screen
        // a sharp core (about a pixel at 1080p) and a soft halo (glow)
        float lightL = exp(-pow(d / 0.0011, 2.0)) + 0.18 * glow * exp(-d / 0.004);

        // the build: how far from its waist this line reaches (u 0..1). Past its threshold it grows outwards;
        // its tip crawls a little so the ends are never frozen.
        float reach = (reachAll - h3 * 0.9) * 3.0 + 0.06 * sin(time * 0.8 + h * 40.0);
        // a line that is not built yet may shoot out of the waist on a beat: it races out and fades as the beat does
        float shoot = step(reach, 0.0) * step(h2, 0.35) * beat;
        reach = max(reach, shoot * (1.0 - beat) * 1.6);
        float grown = smoothstep(reach, reach - 0.08, u);
        float tip = exp(-pow((u - reach) / 0.025, 2.0)) * step(reach, 1.0) * step(0.0, reach) * 1.5; // the growing head

        // light running along the line: from the edges in towards the waist, each line at its own pace
        float q = fract(u * (0.6 + 0.6 * h2) + time * flow * (0.2 + 0.4 * h2) + h * 9.0);
        float run = pow(q, 6.0) * 2.5;
        // the beat: a bright pulse runs out from the waist along half of the lines (only lines, not the screen)
        float pulse = exp(-pow((u - (1.0 - beat)) / 0.05, 2.0)) * beat * step(h, 0.5) * 3.0;
        float b = (0.2 + 0.8 * h2 * h2) * (0.7 + 1.5 * sp) * (0.5 + run + pulse);
        b = b * grown + tip * (0.4 + h2) + shoot * 2.0 * grown;
        b *= step(0.25, hash(vec2(id, seed + 5.7)));                 // some numbers have no line: gaps, less regular
        b *= smoothstep(1.5, 0.7, abs(id) / N);                     // the outermost lines fade out
        acc += lineColour(h) * lightL * b;
    }
    // where the lines come closer than about two pixels they would flicker (moire): there they melt into their
    // average, a soft sheen, which is also what makes the waist one bright band
    float sharp = smoothstep(0.0012, 0.004, spacing);
    vec3 sheen = mix(colA, vec3(1.0), 0.3) * 0.5 * (0.5 + 0.2 * glow) * exp(-pow(y / w, 2.0) * 2.5)
               * smoothstep(1.05, 0.6, u / (reachAll * 1.2)) * min(0.0035 / max(spacing, 1e-4), 1.0);
    return mix(sheen, acc, sharp);
}

// where the ray (from the camera at the origin, direction r) hits the plane at depth z: x along the bundle, y, and t
// (the distance factor). Returns false when the ray never reaches the plane (looking past it, at the horizon).
bool hitPlane(vec3 r, float z, float camX, out float x, out float y, out float t)
{
    if (r.z < 0.02) return false;
    t = z / r.z;
    x = camX + t * r.x;
    y = t * r.y;
    return true;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);

    // the build: the energy in stages (smoothstep), never below the build control
    B = max(clamp(build, 0.0, 1.0), smoothstep(0.1, 0.7, energy));

    // the audio: the bass squeezes the waists, the build widens the bundle and speeds the light
    pinchW = pinch * (1.0 + 0.2 * sin(time * 0.4)) * (1.0 - 0.5 * clamp(bass, 0.0, 1.0));
    spreadW = spread * (0.8 + 0.3 * B);
    flow = speed * (0.6 + 1.6 * B);
    float N = floor(lines);

    // the camera: it flies along x. Loud adds a surge forward (level goes up fast, down slowly, so the surge is
    // a rush that never runs backwards much). angle turns it to look down the bundle, swaying slowly; a slight roll.
    float camX = speed * (0.55 * time + 0.5 * lv) + 0.9;
    float yaw = angle * (1.0 + 0.12 * sin(time * 0.11));
    float roll = 0.04 * sin(time * 0.17);
    vec2 q = mat2(cos(roll), -sin(roll), sin(roll), cos(roll)) * p;
    vec3 fw = vec3(sin(yaw), 0.0, cos(yaw));
    vec3 rt = vec3(cos(yaw), 0.0, -sin(yaw));
    vec3 r = rt * q.x + vec3(0.0, q.y, 0.0) + fw * 1.0;           // the ray through this pixel (focal length 1)

    // four planes far to near: depth z, bend k, count, seed, and how much the build lets them in.
    // Far planes have smaller hourglasses on screen and stream past slower: parallax.
    vec3 col = vec3(0.0);
    float x, y, t;
    float w4 = smoothstep(0.55, 0.9, B);
    float w3 = smoothstep(0.3, 0.65, B);
    float w2 = 0.35 + 0.65 * smoothstep(0.1, 0.4, B);
    if (w4 > 0.0 && hitPlane(r, 2.6, camX + 1.1, x, y, t)) col += layer(x, y, t, 3.0, floor(N * 0.5), 4.0) * 0.8 * w4 * exp(-t * 0.12);
    if (w3 > 0.0 && hitPlane(r, 1.8, camX + 2.3, x, y, t)) col += layer(x, y, t, 1.2, floor(N * 0.6), 3.0) * 0.7 * w3 * exp(-t * 0.12);
    if (hitPlane(r, 1.35, camX + 0.5, x, y, t)) col += layer(x, y, t, 2.3, floor(N * 0.8), 2.0) * 0.9 * w2 * exp(-t * 0.12);
    if (hitPlane(r, 1.0, camX, x, y, t)) col += layer(x, y, t, 1.6, N, 1.0) * exp(-t * 0.12);
    col *= 1.0 + 0.6 * B;

    // the bloom around the waists of the nearest plane: bright where the bundle is narrow, soft in y.
    // The beat flashes only these bands (partial flashes), the waist snaps with the bass above.
    if (hitPlane(r, 1.0, camX, x, y, t)) {
        float u = abs(fract(x / L + 0.5) - 0.5) * 2.0;
        float band = exp(-pow(y / (pinchW * 1.2 + 0.03 * t), 2.0)) * exp(-u * 3.5) / (0.6 + 0.4 * t);
        col += mix(colA, vec3(0.9, 1.0, 0.85), 0.4) * band * (0.2 * glow + 0.45 * beat + 0.25 * B);
    }

    // the room: a faint coloured haze along the horizon, so the far end is never a hole
    float hz = exp(-abs(q.y) * 7.0) * smoothstep(-0.3, 0.6, r.x / length(r)) * angle;
    col += mix(bg * 6.0, colB, 0.25) * hz * 0.12;

    col = 1.0 - exp(-col * 1.2);                                 // soft tone map: the bands glow instead of clipping
    col = bg + col;
    col += (hash(tc * 1213.0 + fract(time * 7.0)) - 0.5) * 0.025; // a little extra fine grain
    outColor = vec4(finish(col, p, 0.5), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16v-light-lines",
  title: "16v · Light lines",
  intro: `After the Blender 4.x splash: thin lines of light pinch together into bright waists, hourglass after hourglass, and the camera flies along them, near lines streaming past faster than far ones.
    Mostly green, with cyan, deep blue, yellow and orange-red lines. The music builds it up: in loud passages lines grow out of the waists one after another, more layers fade in, the bundle widens and the light runs faster; in quiet passages it slowly falls back to a few calm lines.
    The kick squeezes the waists, every beat sends a pulse out along the lines and shoots a new line out, and loud passages push the camera forward.`,
  frag: FRAG,
  values: { lines: 80, pinch: 0.035, spread: 0.85, speed: 0.6, angle: 0.75, build: 0, glow: 1, ...vec3("colA", [0.25, 0.95, 0.35]), ...vec3("colB", [0.1, 0.25, 1.0]), ...vec3("colC", [1.0, 0.82, 0.25]), ...vec3("bg", [0.006, 0.02, 0.012]) },
  notes: {
    audio: "The energy (the level over a few seconds) builds the picture up (lines grow out of the waists, up to four layers, wider, faster, brighter) and lets it fall back slowly when it gets quiet; rising level also pushes the camera forward. The bass squeezes the waists, the beat sends a pulse out along half the lines, shoots a not yet built line out and flashes the waist bands. Each line has its own band of the spectrum (middle lines low, outer lines high): it pushes the line outwards and brightens it.",
    shader: `Open Fragment Code. main() sets the build B (energy, at least build), makes the camera ray and hits four planes of lines (hitPlane); layer() draws the lines on one plane: it turns the hit point's height into a line number (o), measures the distance to the nearest lines and decides how far each line has grown (reach). lineColour() gives each line its colour.
      speed = flight and light speed, angle = 0 side view .. 1.2 looking down the bundle, build = the least build-up (for quiet music), pinch = the waist's width, spread = the width between waists, lines = lines per layer.
      Cost: up to 4 planes x 3 lines per pixel, no loops over the lines themselves: cheap.`,
  },
  still: 90,
}];
