// 16x Sound ring: a ring of thin glowing lines lying on a dark floor, seen from above at an angle, lifted into peaks by
// the spectrum (a spectrum wrapped around a circle). One CustomShader_v2.
import { AUDIO_HEAD, LOOK_GLSL, vec3, type Look } from "./look.ts";

const FRAG = AUDIO_HEAD + `UNI float rings;  // range 12 40
UNI float height; // range 0 1.5
UNI float spin;   // range 0 2
UNI float glow;   // range 0 2
UNI vec3 colA;    // color
UNI vec3 colB;    // color
UNI vec3 bg;      // color
` + LOOK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The camera. A point on the floor at angle th on a ring of radius R, lifted by h, lands on the screen at
//   x = R cos(th) * F / w,   y = (R sin(th) * TILT + h) * F / w + Y0,   w = DIST + R sin(th) * DEPTH
// w is its distance from the camera: the far side of the ring (sin > 0) is further away, so smaller and higher up.
// That's the whole 3D: a circle lying on the floor becomes an ellipse in perspective, a height just moves up.
// ---------------------------------------------------------------------------------------------------------------
#define F 1.4
#define DIST 2.6
#define TILT 0.5
#define DEPTH 0.85
#define Y0 0.0
#define TAU 6.2832
#define HMAX 0.4   // the highest a line can rise (x height): lets main() skip lines far from a pixel

// How high ring k (0 inner .. 1 outer) stands at angle th. The spectrum goes round the ring twice, mirrored
// (bass, up to highs, back down to bass), so the ring closes without a seam. The shader keeps no older spectra,
// so the rings differ in other ways: each is turned a little further (k * 1.4), and a noise that runs outwards
// through the rings with time scales the peaks; together they read like an older spectrum on the outer lines.
float ringHeight(float th, float k, float lv)
{
    float a = th + time * spin * 0.12 + k * 1.4;
    float f = abs(mod(a, TAU) - 3.1416) / 3.1416;           // 0 .. 1 .. 0 around the ring: mirrored, no seam
    float s = spectrum(f * 0.75);
    vec2 c = vec2(cos(a), sin(a));                          // noise read on a circle: no seam either
    float run = vnoise(c * 2.2 + vec2(0.0, k * 3.0 - time * 0.5));   // the "older shapes", running outwards
    float env = pow(max(sin(3.1416 * k), 0.0), 0.8);                // the middle rings stand highest: a ridge
    float peaks = s * s * (0.35 + 1.1 * run) * env * (0.7 + 0.6 * clamp(lv, 0.0, 1.5));
    // silence: a low breathing landscape, so the lines never lie flat
    float calm = vnoise(c * 3.0 + vec2(k * 2.0 - time * 0.25, time * 0.1)) * env * (0.035 + 0.02 * sin(time * 0.6));
    // a beat: a ripple running out through the rings (beat falls 1 -> 0, so the ripple sits at k = 1 - beat)
    float rip = beat * exp(-pow((k - (1.0 - beat)) * 6.0, 2.0)) * 0.07;
    return height * min(0.35 * peaks + calm + rip, HMAX);
}

// The faint grid on the floor: the pixel taken back down to the floor (h = 0), lines every 0.25 units.
// (The horizon, where den reaches 0, lies above the frame with these numbers; no branch, so fwidth stays valid.)
float floorGrid(vec2 p)
{
    float yy = p.y - Y0;
    float den = max(F * TILT - yy * DEPTH, 0.01);
    float z = yy * DIST / den;                              // depth on the floor (as R sin th)
    float w = DIST + z * DEPTH;
    vec2 fl = vec2(p.x * w / F, z / TILT);
    vec2 g = abs(fract(fl * 4.0 + 0.5) - 0.5) / (fwidth(fl * 4.0) + 1e-4);
    float line = 1.0 - clamp(min(g.x, g.y), 0.0, 1.0);
    return line * exp(-length(fl) * 0.9) * smoothstep(-1.2, 0.0, -z * 0.5);
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float px = fwidth(p.y);
    float lv = clamp(level, 0.0, 1.5);
    float n = floor(rings);

    vec3 col = bg + colA * 0.025 * exp(-pow(length((p - vec2(0.0, Y0)) * vec2(0.6, 1.6)), 2.0) * 3.0);   // a soft light in the ring
    col += colA * 0.07 * floorGrid(p);

    vec3 lines = vec3(0.0);
    for (int i = 0; i < 40; i++)
    {
        if (float(i) >= n) break;
        float k = float(i) / max(n - 1.0, 1.0);
        float R = mix(0.5, 1.05, k);
        // the two arcs of the ring that pass this pixel's column: front (near, lower) and back (far, higher).
        // x = R cos(th) F / w has no simple inverse because w depends on th: three fixed-point steps find th.
        for (int side = 0; side < 2; side++)
        {
            float sg = side == 0 ? -1.0 : 1.0;
            float w = DIST;
            float c = 0.0, s = 0.0;
            for (int it = 0; it < 3; it++)
            {
                c = clamp(p.x * w / (R * F), -1.0, 1.0);
                s = sg * sqrt(1.0 - c * c);
                w = DIST + R * s * DEPTH;
            }
            // Skip this arc early if the pixel can not be near its line: lines only rise (h >= 0), at most HMAX x height.
            // Most arcs are skipped this way; the cost is in the few near the pixel.
            if (abs(p.x * w / (R * F)) > 1.0) continue;                  // the column misses the ring
            float yBase = R * s * TILT * F / w + Y0;
            float margin = px * 24.0;                                    // how far the glow reaches
            if (p.y < yBase - margin || p.y > yBase + height * HMAX * F / w + margin) continue;
            float th = atan(s, c);
            float h = ringHeight(th, k, lv);
            float y = yBase + h * F / w;
            // distance to the line: the vertical distance, corrected by the line's slope (steep flanks of a peak
            // would get thin otherwise). The slope from a second point a little further round the ring.
            float th2 = th + 0.004;
            float w2 = DIST + R * sin(th2) * DEPTH;
            vec2 q2 = vec2(R * cos(th2) * F / w2, (R * sin(th2) * TILT + ringHeight(th2, k, lv)) * F / w2 + Y0);
            vec2 dir = normalize(q2 - vec2(R * c * F / w, y) + vec2(1e-6, 0.0));
            // (not below 0.3 of it: where the ring turns away at its ends the line runs vertical, and the formula would
            // stretch it into a tall stripe)
            float d = abs(p.y - y) * max(abs(dir.x), 0.3);
            float depthFade = 1.6 / w;                          // far lines dimmer
            float hk = clamp(h / max(height * 0.2, 0.01), 0.0, 1.0);    // how high: the colour of the peaks
            vec3 lc = mix(colA, colB, hk) * depthFade * (0.55 + 0.5 * hk + 0.35 * lv);
            float core = exp(-pow(d / (px * 0.9), 2.0));        // a line about one pixel thin
            float halo = exp(-d / (px * 6.0)) * 0.12 * glow;    // the bloom
            // sparkles: a few points along each line twinkle
            float along = (th / TAU + 0.5) * 300.0;
            float cell = floor(along);
            float tw = step(0.97, hash(vec2(cell, float(i)))) * pow(0.5 + 0.5 * sin(time * (2.0 + 4.0 * hash(vec2(float(i), cell))) + cell), 6.0);
            float spark = tw * exp(-pow(d / (px * 1.3), 2.0)) * exp(-pow((fract(along) - 0.5) * 5.0, 2.0)) * (1.0 + 2.0 * beat);
            lines += lc * (core + halo + spark * 1.5);
        }
    }
    col += lines;
    col = col / (1.0 + col * 0.25);                             // soft shoulder: bright crossings don't clip hard
    outColor = vec4(finish(col, p, 0.6), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16x-sound-ring",
  title: "16x · Sound ring",
  intro: `After a Blender loop of a spectrum bent into a ring.
    Thirty thin violet lines lie in a ring on a dark floor, seen from above at an angle. The sound lifts them into peaks all round:
    the spectrum, bass to highs and back, each line turned a little further, so the outer lines look like older shapes.
    Loud = higher and brighter; a beat runs out through the rings as a ripple; in silence the lines breathe low.`,
  frag: FRAG,
  values: { rings: 30, height: 1, spin: 0.5, glow: 1, ...vec3("colA", [0.55, 0.36, 1.0]), ...vec3("colB", [0.95, 0.78, 1.0]), ...vec3("bg", [0.018, 0.01, 0.035]) },
  notes: {
    audio: `The spectrum is the peaks round the ring (bass and highs both twice, mirrored); the level makes them higher and brighter.
      Each beat sends a ripple from the inner line to the outer one; the sparkles flash with it.`,
    shader: `The 3D is one formula (comment at the top): a point on the floor at angle th on a ring of radius R goes to x = R cos(th) F / w, y = (R sin(th) TILT + h) F / w.
      main() goes through the rings; for each it finds the two angles (front and back of the ring) whose x is this pixel's x (three fixed-point steps),
      asks ringHeight() how high the ring stands there, and draws a thin glowing line by the distance to that height (dFdx keeps it thin where it is steep).
      ringHeight(): the spectrum around the circle (mirrored), turned per ring, scaled by a noise that runs outwards, plus a calm noise and the beat's ripple.
      floorGrid() takes the pixel back to the floor for the faint grid. Controls: rings, height, spin (how fast the ring turns), glow (bloom), colA (lines), colB (peaks), bg.
      Cost: rings x 2 arcs per pixel (60 at 30 rings), each a few multiplications; an arc that can not reach the pixel (lines only rise, at most HMAX) is skipped there. Only the few arcs near a pixel read the spectrum and two noises, twice (for the slope).`,
  },
  still: 60,
}];
