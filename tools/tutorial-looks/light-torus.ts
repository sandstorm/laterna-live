// 16p Light torus: a big donut made only of thin glowing lines, turning slowly, a funnel of rings through its hole.
// After a Blender loop (long-exposure light lines on a torus). The `shape` control swaps the torus for a sphere, a
// tube or a spiral vortex (and morphs in between). One CustomShader: a small ray tracer that does not shade a solid
// surface but collects light wherever a ray crosses one of the shape's lines.
import { AUDIO_HEAD, LOOK_GLSL, type Look, vec3 } from "./look.ts";

const FRAG = AUDIO_HEAD + `UNI float shape;  // range 0 3
UNI float speed;  // range 0 2
UNI float lines;  // range 16 96
UNI float glow;   // range 0 2
UNI float funnel; // range 0 1
UNI vec3 colA;    // color
UNI vec3 colB;    // color
UNI vec3 bg;      // color
` + LOOK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The idea. The shape is not a solid: it is a see-through shell of light lines, like a long exposure of lights
// moving over a donut. So we do not look for the first surface a ray hits and shade it. We walk along the ray and,
// every time it crosses the shell (front side, back side, the funnel), we ask: is this point on one of the lines?
// If yes, we add its light. Far crossings count less (depth). Light adds up, so where lines overlap it gets brighter.
//
// Coordinates on the shape: every shape here is round about its own y axis, so the same two angles work for all:
//   u = the angle around the axis (0..1, "the long way" round a torus),
//   v = the angle around a centre circle of radius Rc (for the torus: around the tube, "the short way";
//       Rc = 0 for the others, then v is like a latitude).
// Lines at constant v run the long way, lines at constant u the short way.
// ---------------------------------------------------------------------------------------------------------------

const float TAU = 6.2831853;

// set once per pixel in main(): the audio swell and the shape's own numbers
float swell;   // 1 in silence, a little more on a bass hit: the shape breathes with the kick
float tubeR;   // the torus' tube radius
float Rc;      // radius of the centre circle the v angle is measured around (torus 1, others 0)
float helix;   // how many turns the long lines make while going round once (vortex: they become spirals)

mat3 rotX(float a) { float c = cos(a), s = sin(a); return mat3(1.0, 0.0, 0.0, 0.0, c, s, 0.0, -s, c); }
mat3 rotY(float a) { float c = cos(a), s = sin(a); return mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c); }
mat3 rotZ(float a) { float c = cos(a), s = sin(a); return mat3(c, s, 0.0, -s, c, 0.0, 0.0, 0.0, 1.0); }

// signed distance to a capped solid: d.x across the side, d.y beyond the top/bottom cap (the usual capped-cylinder trick)
float capped(vec2 d) { return min(max(d.x, d.y), 0.0) + length(max(d, 0.0)); }

// signed distance from p to shape k: 0 torus, 1 sphere, 2 tube (a short fat cylinder), 3 spiral vortex (an hourglass)
float shapeDist(int k, vec3 p)
{
    float rho = length(p.xz);                                  // distance from the axis
    if (k == 0) return length(vec2(rho - 1.0, p.y)) - tubeR;   // torus: a circle of radius 1, thickened by tubeR
    if (k == 1) return length(p) - 1.2 * swell;
    if (k == 2) return capped(vec2(rho - 1.1 * swell, abs(p.y) - 0.6));
    // hourglass: the radius grows from a narrow waist (0.3) towards top and bottom. Not an exact distance, so
    // it is scaled down (x 0.6): the walk then takes smaller, safe steps.
    float r = sqrt(0.09 + 1.2 * p.y * p.y) * swell;
    return capped(vec2((rho - r) * 0.6, abs(p.y) - 0.9));
}

// the shape for the control "shape": whole numbers pick one, in between the two distances are blended (a morph)
float shapeAt(vec3 p)
{
    float s = clamp(shape, 0.0, 3.0);
    int k = int(floor(s));
    float f = smoothstep(0.0, 1.0, s - float(k));
    if (k >= 3 || f <= 0.0) return shapeDist(min(k, 3), p);
    return mix(shapeDist(k, p), shapeDist(k + 1, p), f);
}

// the funnel through the hole: a cone narrowing down to a point far below (apex at y = -1.7, rim 0.5 at y = 0.35)
float funnelDist(vec3 p)
{
    float y = clamp((p.y + 1.7) / 2.05, 0.0, 1.0);
    float r = 0.5 * pow(y, 1.6);
    return max((length(p.xz) - r) * 0.5, abs(p.y + 0.675) - 1.025);
}

// the light of one thin line, given d = distance to the line's centre in "line cells" (0 .. 0.5):
// a sharp core plus a wide soft halo (the glow control)
float lineLight(float d) { return exp(-d * d * 130.0) + 0.3 * glow * exp(-d * 9.0); }

// The light where the ray crosses the shape at p. sp = how fast the highlights travel, lv = the level.
vec3 shadeShape(vec3 p, float sp, float lv)
{
    float rho = length(p.xz);
    float u = atan(p.z, p.x) / TAU;            // around the axis, -0.5 .. 0.5
    float v = atan(p.y, rho - Rc) / TAU;       // around the tube (or latitude), -0.5 .. 0.5
    // the vortex opens like a cone, where that angle hardly changes: there the height is the second coordinate
    if (helix > 0.0) v = p.y * 0.35;
    float N = floor(lines * (2.0 - Rc));      // the bigger shapes (Rc 0) get twice the lines, so they stay as fine

    // the long lines: constant v. a counts lines; helix > 0 tilts them into spirals (a whole number keeps the seam closed)
    float a = v * N + u * helix;
    float id = floor(a + 0.5);
    float lid = mod(id, N);                    // the line's number 0..N-1, for its random values
    float h = hash1(lid + 3.1);
    float d = abs(a - id);
    // each line has its own brightness; the spectrum lifts lines (line number = frequency) when there is sound
    float bright = (0.3 + 0.7 * h) * (0.7 + 1.2 * spectrum(lid / N));
    // a highlight travelling along each line: a sawtooth in u, sharp at the head, a fading tail behind it.
    // Two per line, each line at its own speed and phase.
    float q = fract(u * 2.0 + h * 5.0 - time * sp * (0.15 + 0.35 * h));
    float streak = pow(q, 14.0) * 4.0 * step(0.35, hash1(lid + 9.7));
    // the beat: a bright band runs once round the shape along every long line (0.5 s, the beat's envelope)
    float pd = abs(fract(u - (1.0 - beat) + 0.5) - 0.5);
    float pulse = beat * exp(-pd * pd * 300.0) * 2.5;
    float longL = lineLight(d) * bright * (1.0 + streak + pulse);

    // the short lines: constant u (fewer, dimmer); faded near the axis, where they would all meet (sphere poles)
    float b = u * floor(N * 0.5) - v * helix * 4.0;   // vortex: these twist the other way, a criss-cross of spirals
    float db = abs(b - floor(b + 0.5));
    float shortL = lineLight(db) * 0.25 * smoothstep(0.0, 0.4, rho);

    // colour: cyan-blue and mint, drifting over the surface and varying a little per line
    float m = clamp(0.5 + 0.45 * sin(u * TAU + v * TAU * 2.0 + time * 0.2) + (h - 0.5) * 0.5, 0.0, 1.0);
    vec3 c = mix(colA, colB, m);
    float open = helix > 0.0 ? smoothstep(0.88, 0.8, abs(p.y)) : 1.0;   // the vortex is open: no lines on its lids
    return c * (longL + shortL) * (1.4 + 1.4 * lv) * open;
}

// The light where the ray crosses the funnel: rings that are a helix (one turn per ring), denser towards the point,
// flowing down into it.
vec3 shadeFunnel(vec3 p, float sp, float lv)
{
    float u = atan(p.z, p.x) / TAU;
    float y = clamp((p.y + 1.7) / 2.05, 0.0, 1.0);             // 0 at the point, 1 at the rim
    float s = pow(y, 0.6) * 18.0 + u + time * sp * 0.6;        // + time: the rings move down
    float d = abs(fract(s) - 0.5);
    float ring = exp(-pow(0.5 - d, 2.0) * 160.0);               // light where s is a whole number
    return mix(colB, colA, y) * ring * funnel * (0.6 + 0.8 * lv) * smoothstep(0.0, 0.5, y)
         * smoothstep(0.34, 0.3, p.y);                          // not on the funnel's flat lid
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);

    // the audio: bass swells the shape a little, the level speeds up the highlights
    swell = 1.0 + 0.06 * bass;
    tubeR = 0.42 * (1.0 + 0.15 * bass);
    float s = clamp(shape, 0.0, 3.0);
    Rc = 1.0 - smoothstep(0.0, 1.0, clamp(s, 0.0, 1.0));      // torus 1, sphere and the rest 0
    helix = s > 2.5 ? 6.0 : 0.0;                               // the vortex' lines are spirals
    float sp = speed * (1.0 + 1.5 * lv);

    // the camera: above and in front, looking down at the centre
    vec3 ro = vec3(0.0, 2.1, 2.5);
    vec3 fw = normalize(vec3(0.0, -0.1, 0.0) - ro);
    vec3 rt = normalize(cross(fw, vec3(0.0, 1.0, 0.0)));
    vec3 up = cross(rt, fw);
    vec3 rd = normalize(p.x * rt + p.y * up + 1.25 * fw);

    // the shape turns: slowly round its axis (never still), with a gentle wobble of its tilt.
    // Instead of turning the shape we turn the camera the other way (once per pixel, not per step).
    mat3 M = rotY(time * (0.05 + 0.1 * speed)) * rotX(0.28 + 0.08 * sin(time * 0.13)) * rotZ(0.12 * sin(time * 0.09));
    ro = ro * M;   // v * M = transpose(M) * v: into the shape's own space
    rd = rd * M;

    // only walk where the shape can be: inside a sphere of radius 1.85 round the centre
    float bc = dot(ro, rd), cc = dot(ro, ro) - 1.85 * 1.85, disc = bc * bc - cc;
    vec3 col = vec3(0.0);
    float mind = 10.0;                     // how close the ray came to any surface: a soft haze round the shape
    if (disc > 0.0) {
        float t = -bc - sqrt(disc), t1 = -bc + sqrt(disc);
        float tNear = t;
        int hits = 0;
        // The walk (sphere tracing on the unsigned distance): step by the distance to the nearest surface; when
        // that is tiny we are on a surface: add its light, hop a little past it and go on to the next crossing.
        for (int i = 0; i < 80; i++) {
            if (t > t1) break;
            vec3 q = ro + rd * t;
            float ds = abs(shapeAt(q));
            float df = funnel > 0.01 ? abs(funnelDist(q)) : 10.0;
            float d = min(ds, df);
            mind = min(mind, d);
            if (d < 0.0025) {
                float depth = exp(-(t - tNear) * 0.55);                 // far side dimmer
                col += (ds < df ? shadeShape(q, sp, lv) : shadeFunnel(q, sp, lv)) * depth;
                if (++hits >= 6) break;
                t += 0.04;
            } else {
                t += d * 0.9;
            }
        }
    }
    // a faint haze where rays pass close to the shell, and a little light in the middle
    col += colA * 0.05 * glow * exp(-mind * 7.0) * (0.8 + lv);
    col += colB * 0.05 * exp(-length(p) * 3.0);
    col = 1.0 - exp(-col * 1.1);           // soft tone map: overlaps glow instead of clipping
    outColor = vec4(finish(bg + col, p, 0.55), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16p-light-torus",
  title: "16p · Light torus",
  intro: `After a Blender loop of a torus drawn in long-exposure light: a big donut made only of thin glowing lines, the long way and the short way round, turning slowly; through its hole a funnel of rings spirals down to a point.
    Highlights run along the lines; far lines are dimmer. The shape control swaps the torus for a sphere, a tube or a spiral vortex (in between they morph).
    Loud = faster, brighter highlights; the kick makes the shape swell, each beat sends a pulse of light round it.`,
  frag: FRAG,
  values: { shape: 0, speed: 0.7, lines: 56, glow: 1, funnel: 1, ...vec3("colA", [0.22, 0.62, 1.0]), ...vec3("colB", [0.35, 1.0, 0.72]), ...vec3("bg", [0.004, 0.016, 0.02]) },
  notes: {
    audio: "The level speeds up the highlights and brightens every line; the bass swells the shape; each beat sends a bright band once round all long lines. The spectrum sets each long line's brightness (line number = frequency).",
    shader: `Open Fragment Code. main() sets up the camera, turns it round the shape and walks each ray through it; at every crossing of the shell it adds the light of shadeShape() (the lines) or shadeFunnel() (the rings in the hole).
      shapeDist() holds the four shapes as distance functions; shapeAt() picks or morphs them (control shape 0-3). lineLight() is one line's profile: a sharp core and a soft halo (glow).
      lines = how many long lines; speed = turning and highlights; funnel = the funnel's brightness (0 = off). Cost: up to 80 steps of a few distance functions per pixel.`,
  },
  still: 120,
}];
