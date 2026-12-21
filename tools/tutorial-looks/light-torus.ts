// 16p Light torus: a big donut made only of thin glowing lines, turning slowly, a funnel of rings through its hole.
// After a Blender loop (long-exposure light lines on a torus). The `shape` control swaps the torus for a sphere, a
// tube, a spiral vortex, a trefoil knot, two linked rings or a waving sheet (in between they morph). `fly` takes
// the camera from the outside view onto a roller-coaster path through the hole. One CustomShader: a small ray tracer
// that does not shade a solid surface but collects light wherever a ray crosses one of the shape's lines.
import { AUDIO_HEAD, LOOK_GLSL, type Look, vec3 } from "./look.ts";

const FRAG = AUDIO_HEAD + `UNI float shape;       // range 0 6
UNI float speed;       // range 0 2
UNI float lines;       // range 16 96
UNI float glow;        // range 0 2
UNI float fly;         // range 0 1
UNI float funnel;      // range 0 1
UNI float funnelDepth; // range 0.5 3
UNI float funnelWidth; // range 0.2 1.2
UNI float funnelRings; // range 4 40
UNI float funnelSpeed; // range -2 2
UNI vec3 colA;         // color
UNI vec3 colB;         // color
UNI vec3 bg;           // color
` + LOOK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The idea. The shape is not a solid: it is a see-through shell of light lines, like a long exposure of lights
// moving over a donut. So we do not look for the first surface a ray hits and shade it. We walk along the ray and,
// every time it crosses the shell (front side, back side, the funnel), we ask: is this point on one of the lines?
// If yes, we add its light. Far crossings count less (depth). Light adds up, so where lines overlap it gets brighter.
//
// Coordinates on a shape: every shape gets two numbers u and v that run over its surface (shapeCoords()):
//   u = "the long way" (round the torus' axis, along the knot's or a ring's tube, along x on the sheet),
//   v = "the short way" (round the tube, the latitude on the sphere, along z on the sheet).
// Lines at constant v run the long way, lines at constant u the short way. Where u * count is a whole number,
// there is a line: that is all a "line" is here.
//
// The shapes (control shape): 0 torus, 1 sphere, 2 tube, 3 spiral vortex, 4 trefoil knot, 5 two linked rings,
// 6 a waving sheet. Between two whole numbers one shape flows into the next (a morph), over the whole step:
//   the form: the two distances are mixed (morphDist), so the shell itself bends from one shape into the other;
//   the lines: each shape has its own u/v, which cannot be mixed (the pattern would jump). So the shell carries both
//   line patterns, and their light is mixed: the old lines fade out while the new ones fade in, on the same shell.
// ---------------------------------------------------------------------------------------------------------------

const float TAU = 6.2831853;

// set once per pixel in main(): the audio swell and the moving parts of the shapes
float swell;     // 1 in silence, a little more on a bass hit: the shape breathes with the kick
float tubeR;     // the torus' tube radius
mat3 ringA;      // shape 5: how each of the two linked rings is turned (they rock against each other)
mat3 ringB;
float ringSpin;  // shape 5: how far the lines have run along the rings (they spin in opposite directions)
float waveT;     // shape 6: the wave's phase (time x speed)
float pxRef;     // 1/1080 of the frame's height in pixels: line widths on screen are the same at every resolution
float sheetR;    // shape 6: how thick the sheet is: 0, but puffed up while it morphs (see morphDist)
mat3 waveTilt;  // shape 6: the sheet is tipped, so the camera looks across it at a low angle (the waves stand up more)

mat3 rotX(float a) { float c = cos(a), s = sin(a); return mat3(1.0, 0.0, 0.0, 0.0, c, s, 0.0, -s, c); }
mat3 rotY(float a) { float c = cos(a), s = sin(a); return mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c); }
mat3 rotZ(float a) { float c = cos(a), s = sin(a); return mat3(c, s, 0.0, -s, c, 0.0, 0.0, 0.0, 1.0); }

// signed distance to a capped solid: d.x across the side, d.y beyond the top/bottom cap (the usual capped-cylinder trick)
float capped(vec2 d) { return min(max(d.x, d.y), 0.0) + length(max(d, 0.0)); }

// distance to a torus lying in the local xz plane: centre circle radius R, tube radius r
float torus(vec3 p, float R, float r) { return length(vec2(length(p.xz) - R, p.y)) - r; }

// ---- the trefoil knot -------------------------------------------------------------------------------------------
// A trefoil is a "(2,3) torus knot": a curve that goes twice round the y axis while it winds three times round a
// ring (radius KR) - so it lies on an imaginary torus. Cheap trick for its distance: in the half plane at the
// point's angle phi, the curve passes through exactly two spots (once per trip round the axis), at the angles
// 1.5 x phi and 1.5 x (phi + one turn) on a small circle of radius Kr. The distance to the nearer spot, minus the
// tube radius, is the distance to the knot's tube: two lengths instead of a search along the curve. It is not
// exact (the tube's cross-section is taken in that half plane, not across the curve), so the walk scales it by 0.6.
// Also hands back where on the knot we are: uK along it (0..1 for the whole knot), o = offset from the tube centre.
const float KR = 0.85, Kr = 0.4, Kt = 0.15;
float knot(vec3 p, out float uK, out vec2 o)
{
    float phi = atan(p.z, p.x);
    vec2 q = vec2(length(p.xz) - KR, p.y);
    float best = 1e9;
    for (int k = 0; k < 2; k++) {
        float a = phi + TAU * float(k);                 // which of the two trips round the axis
        vec2 c = Kr * vec2(cos(1.5 * a), sin(1.5 * a));  // where the curve crosses this half plane
        float dd = length(q - c);
        if (dd < best) { best = dd; uK = a / (2.0 * TAU); o = q - c; }
    }
    return (best - Kt * swell) * 0.6;
}

// ---- the waving sheet -------------------------------------------------------------------------------------------
// height of the sheet over the point (x, z): two crossing waves and a ring running outward; the bass lifts them
float waveH(vec2 xz)
{
    float amp = 0.17 + 0.25 * bass;
    return amp * sin(xz.x * 3.1 + waveT) * cos(xz.y * 2.3 - waveT * 0.8)
         + 0.06 * sin(length(xz) * 5.0 - waveT * 2.0)
         + 0.3 * bass * exp(-dot(xz, xz) * 1.5);              // the kick lifts its middle
}

// signed distance from p to shape k (negative inside: the morph needs the sign, the walk only the size)
float shapeDist(int k, vec3 p)
{
    float rho = length(p.xz);                                  // distance from the axis
    if (k == 0) return torus(p, 1.0, tubeR);                   // torus: a circle of radius 1, thickened by tubeR
    if (k == 1) return length(p) - 1.2 * swell;
    if (k == 2) return capped(vec2(rho - 1.1 * swell, abs(p.y) - 0.6));
    if (k == 3) {
        // hourglass: the radius grows from a narrow waist (0.3) towards top and bottom. Not an exact distance, so
        // it is scaled down (x 0.6): the walk then takes smaller, safe steps.
        float r = sqrt(0.09 + 1.2 * p.y * p.y) * swell;
        return capped(vec2((rho - r) * 0.6, abs(p.y) - 0.9));
    }
    if (k == 4) { float u; vec2 o; return knot(p, u, o); }
    if (k == 5) {
        // two rings 0.9 apart on the x axis, one lying flat, one standing: each passes through the other's hole
        float rt = 0.2 * swell;
        return min(torus(ringA * (p - vec3(-0.45, 0.0, 0.0)), 0.8, rt), torus(ringB * (p - vec3(0.45, 0.0, 0.0)), 0.8, rt));
    }
    // the sheet: how far above or below it (x 0.45: it is steep in places), and beyond its round edge (radius 1.35)
    vec3 w = waveTilt * p;
    float h = (w.y - waveH(w.xz)) * 0.45, edge = length(w.xz) - 1.35;
    if (sheetR <= 0.0 && edge < 0.0) return h;                 // signed: main() needs a clean slope right at the sheet
    return length(vec2(h, max(edge, 0.0))) - sheetR;
}

// The shell during a morph: the mixed distance of two shapes (f = 0: all kA, 1: all kB). Where the mix is 0, there is
// the shell; as f moves, it slides from one shape to the other. The sheet has no inside (it is a surface, not a
// body), and a mix with it would tear and then pop up at the end; so while it morphs it is a cushion (sheetR) that
// gets thinner and thinner until only the sheet is left.
// Thin tubes that lie in different places (knot, rings) hardly overlap: their mix would shrink to splinters halfway.
// So the shell is inflated there (puff), most in the middle of the step, not at all at its ends.
float morphDist(int kA, int kB, float f, vec3 p)
{
    float d = shapeDist(kA, p);
    if (f <= 0.0) return d;
    float puff = kA == 3 || kA == 4 ? 0.8 * f * (1.0 - f) : 0.0;
    return mix(d, shapeDist(kB, p), f) - puff;
}

// The surface coordinates of shape k at p (see the top). Also per shape: how many long lines (nL) and short
// lines (nS), helix (long lines turn into spirals), len (how many highlights per line), fadeS (short lines),
// fade (whole shape: open ends, edges) and tint (shifts the colour: the two rings get one colour each).
void shapeCoords(int k, vec3 p, out float u, out float v, out float nL, out float nS, out float helix,
                 out float len, out float fadeS, out float fade, out float tint)
{
    float rho = length(p.xz);
    u = atan(p.z, p.x) / TAU;                                  // round the axis, -0.5 .. 0.5
    helix = 0.0; len = 1.0; fadeS = 1.0; fade = 1.0; tint = 0.0;
    if (k == 0) {
        v = atan(p.y, rho - 1.0) / TAU;                        // round the tube
        nL = floor(lines); nS = floor(lines * 0.5);
    } else if (k <= 3) {
        v = atan(p.y, rho) / TAU;                              // a latitude
        nL = floor(lines * 2.0); nS = floor(lines);            // bigger shapes: twice the lines, so they stay as fine
        fadeS = smoothstep(0.0, 0.4, rho);                     // short lines would all meet at the poles
        if (k == 3) {
            // the vortex opens like a cone, where the latitude hardly changes: there the height is the second
            // coordinate, and the lines become a criss-cross of spirals
            v = p.y * 0.35; helix = 6.0;
            fade = smoothstep(0.88, 0.8, abs(p.y));            // open: no lines on its lids
        }
    } else if (k == 4) {
        vec2 o;
        knot(p, u, o);                                         // u along the whole knot
        v = atan(o.y, o.x) / TAU;                              // round its tube
        nL = floor(lines * 0.3); nS = floor(lines * 1.2);      // a thin tube, but a long one
        len = 3.0;
    } else if (k == 5) {
        // which ring is nearer, and the torus coordinates in its own frame; the lines run along each ring,
        // the two rings in opposite directions
        vec3 a = ringA * (p - vec3(-0.45, 0.0, 0.0)), b = ringB * (p - vec3(0.45, 0.0, 0.0));
        bool first = torus(a, 0.8, 0.2) < torus(b, 0.8, 0.2);
        vec3 l = first ? a : b;
        u = atan(l.z, l.x) / TAU + (first ? ringSpin : -ringSpin);
        v = atan(l.y, length(l.xz) - 0.8) / TAU;
        nL = floor(lines * 0.5); nS = floor(lines * 0.5);
        tint = first ? -0.35 : 0.35;
    } else {
        // the sheet: a plain grid in x and z, fading out towards its round edge
        vec3 w = waveTilt * p;
        u = w.x * 0.35; v = w.z * 0.35;
        nL = floor(lines * 0.85); nS = floor(lines * 0.45);
        fade = smoothstep(1.35, 1.0, length(w.xz));
        fade *= mix(1.0, 0.5, smoothstep(0.0, 0.012, sheetR));  // the cushion has two sides: half the light each
    }
}

// the light of one thin line, given d = distance to the line's centre in "line cells" (0 .. 0.5):
// a sharp core plus a wide soft halo (the glow control). w < 1 makes it thinner: lines close to the camera
// (when flying) would otherwise be fat smudges; thinned, they streak past as sharp threads.
// px = how many line cells one pixel covers here. A line thinner than a pixel would be hit by some pixels and missed
// by their neighbours (dotted, crawling lines). So the core gets as wide as the pixel and dimmer by the same amount
// (the same light, spread out); where a pixel covers a whole cell, only the average brightness is left, a soft sheen.
float lineLight(float d, float w, float px)
{
    // the other end: close to the camera a cell fills half the screen, and a line as wide as a part of its cell would
    // be a blurry band. So a line is never wider than about 3 pixels of a 1080p frame, its halo about 7 each way.
    float ref = px * pxRef;
    float c = min(w * w / 130.0, 3.4 * ref * ref), c2 = c + 0.5 * px * px;
    float sharp = sqrt(c / c2) * exp(-d * d / c2) + 0.25 * glow * exp(-d * max(9.0 / w, 0.14 / max(ref, 1e-5)));
    float average = w * (0.155 + 0.055 * glow);
    return mix(sharp, average, smoothstep(0.4, 1.0, px));
}

// The light where the ray crosses shape k at p. lv = the level, w = line thinning (near the camera),
// dx, dy = the way on the surface to where the next pixel to the right / above looks (for lineLight's px).
vec3 shadeShape(int k, vec3 p, float lv, float w, vec3 dx, vec3 dy)
{
    float u, v, nL, nS, helix, len, fadeS, fade, tint;
    shapeCoords(k, p, u, v, nL, nS, helix, len, fadeS, fade, tint);
    // how far u and v move from this pixel to the next ones (u and v wrap at 1, so take the short way round)
    float ux, vx, uy, vy, n1, n2, n3, n4, n5, n6, n7;
    shapeCoords(k, p + dx, ux, vx, n1, n2, n3, n4, n5, n6, n7);
    shapeCoords(k, p + dy, uy, vy, n1, n2, n3, n4, n5, n6, n7);
    vec2 du = fract(vec2(ux, uy) - u + 0.5) - 0.5, dv = fract(vec2(vx, vy) - v + 0.5) - 0.5;
    float pxL = length(dv * nL + du * helix), pxS = length(du * nS - dv * helix * 4.0);

    // the long lines: constant v. a counts lines; helix > 0 tilts them into spirals (a whole number keeps the seam closed)
    float a = v * nL + u * helix;
    float id = floor(a + 0.5);
    float lid = mod(id, nL);                   // the line's number 0..nL-1, for its random values
    float h = hash1(lid + 3.1);
    float d = abs(a - id);
    // each line has its own brightness; the spectrum lifts lines (line number = frequency) when there is sound
    float bright = (0.3 + 0.7 * h) * (0.7 + 1.2 * spectrum(lid / nL));
    // a highlight travelling along each line: a sawtooth in u, sharp at the head, a fading tail behind it
    // (longer when loud). len x 2 per line, each line at its own speed and phase.
    float q = fract(u * 2.0 * len + h * 5.0 - time * speed * (0.15 + 0.35 * h) * len);
    float streak = pow(q, 14.0 - 8.0 * min(lv, 1.0)) * 4.0 * step(0.35, hash1(lid + 9.7));
    // the beat: a bright band runs once along every long line (0.5 s, the beat's envelope)
    float pd = abs(fract(u - (1.0 - beat) + 0.5) - 0.5);
    float pulse = beat * exp(-pd * pd * 300.0) * 2.5;
    float longL = 1.4 * lineLight(d, w, pxL) * bright * (1.0 + streak + pulse);

    // the short lines: constant u (fewer, dimmer); the vortex twists them the other way
    float b = u * nS - v * helix * 4.0;
    float db = abs(b - floor(b + 0.5));
    float shortL = lineLight(db, w, pxS) * 0.42 * fadeS;

    // colour: cyan-blue and mint, drifting over the surface and varying a little per line
    float m = clamp(0.5 + 0.45 * sin(u * TAU + v * TAU * 2.0 + time * 0.2) + (h - 0.5) * 0.5 + tint, 0.0, 1.0);
    return mix(colA, colB, m) * (longL + shortL) * (1.4 + 1.4 * lv) * fade;
}

// ---- the funnel -------------------------------------------------------------------------------------------------
// A cone through the hole, from a rim (radius funnelWidth, at y = 0.35) down to a point at y = -funnelDepth.
float funnelDist(vec3 p)
{
    float H = 0.35 + funnelDepth;                              // its height
    float y = clamp((p.y + funnelDepth) / H, 0.0, 1.0);        // 0 at the point, 1 at the rim
    float r = funnelWidth * pow(y, 1.6);                       // bulging in: a trumpet rather than a straight cone
    return max((length(p.xz) - r) * 0.45, abs(p.y - 0.5 * (0.35 - funnelDepth)) - 0.5 * H);
}

// The light where the ray crosses the funnel: rings that are a helix (one turn per ring), denser towards the point,
// flowing down into it (funnelSpeed; negative = up).
vec3 shadeFunnel(vec3 p, float lv, float fv)
{
    float u = atan(p.z, p.x) / TAU;
    float y = clamp((p.y + funnelDepth) / (0.35 + funnelDepth), 0.0, 1.0);
    float s = pow(y, 0.6) * funnelRings + u + time * funnelSpeed;   // + u: one turn per ring, a helix
    float d = abs(fract(s) - 0.5);
    float ring = exp(-pow(0.5 - d, 2.0) * 160.0);               // light where s is a whole number
    return mix(colB, colA, y) * ring * fv * (0.6 + 0.8 * lv) * smoothstep(0.0, 0.5, y)
         * smoothstep(0.34, 0.3, p.y);                          // not on the funnel's flat lid
}

// the slope of the shell's distance at p: it points straight away from the surface
vec3 shellSlope(int kA, int kB, float f, vec3 p)
{
    const vec2 e = vec2(1.0, -1.0);
    const float h = 0.001;
    return (e.xyy * morphDist(kA, kB, f, p + e.xyy * h) + e.yyx * morphDist(kA, kB, f, p + e.yyx * h)
          + e.yxy * morphDist(kA, kB, f, p + e.yxy * h) + e.xxx * morphDist(kA, kB, f, p + e.xxx * h)) / (4.0 * h);
}

// how much funnel each shape gets: the ones with a hole (or room) in the middle keep it; the linked rings
// (they cross in the middle) and the sheet (it would stick through) let it fade
float funnelFor(int k) { return k == 5 || k == 6 ? 0.0 : 1.0; }

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);

    // the audio: bass swells the shapes a little
    swell = 1.0 + 0.06 * bass;
    tubeR = 0.42 * (1.0 + 0.15 * bass);
    // the moving parts: the rings rock against each other (never into one plane: they stay linked) and spin
    float rock = 0.45 * sin(time * 0.3);
    ringA = rotX(rock);
    ringB = rotX(1.5708 - rock);
    ringSpin = time * speed * 0.05;
    waveT = time * (0.4 + 0.8 * speed);
    waveTilt = rotX(0.35);

    // which shape(s): a whole number is one shape; between two, f says how far the first has become the second
    float s = clamp(shape, 0.0, 6.0);
    pxRef = 1.0 / (1080.0 * length(dFdy(p)));
    int kA = int(floor(s));
    float f = smoothstep(0.0, 1.0, s - float(kA));
    int kB = min(kA + 1, 6);
    sheetR = kB == 6 && kA == 5 ? 0.35 * sqrt(1.0 - f) : 0.0;

    // ---- the camera ------------------------------------------------------------------------------------------
    // fly 0: above and in front, looking down at the centre; the shape turns slowly round its axis (never still)
    // with a gentle wobble. Instead of turning the shape we turn the camera the other way (once per pixel).
    // Everything below is in the shape's own space.
    mat3 M = rotY(time * (0.05 + 0.1 * speed)) * rotX(0.28 + 0.08 * sin(time * 0.13)) * rotZ(0.12 * sin(time * 0.09));
    vec3 roO = vec3(0.0, 2.1, 2.5);
    vec3 fwO = normalize(vec3(0.0, -0.1, 0.0) - roO);
    vec3 upO = cross(normalize(cross(fwO, vec3(0.0, 1.0, 0.0))), fwO);
    roO = roO * M; upO = upO * M;                              // v * M = transpose(M) * v: into the shape's space

    // fly 1: a roller coaster. The path coils round the torus' tube (a circle of radius 0.68 round the tube's centre
    // circle, a quarter outside the lines): three coils per trip round the axis, so it dives through the hole three
    // times per lap - off the axis, skimming the inner wall - then swings up, out and over. A closed loop that
    // only depends on the angle ph, so it repeats without a seam. Speed follows speed; a jump in level gives it a
    // little surge forward.
    float ph = time * (0.08 + 0.14 * speed) + 0.05 * lv;
    float th = 3.0 * ph;
    float rp = 0.68, Rr = 1.0 + rp * cos(th);
    vec3 N = vec3(cos(th) * cos(ph), sin(th), cos(th) * sin(ph));    // away from the tube's centre: "up" for the rider
    vec3 roP = vec3(Rr * cos(ph), rp * sin(th), Rr * sin(ph));
    vec3 T = normalize(Rr * vec3(-sin(ph), 0.0, cos(ph)) + 3.0 * rp * vec3(-sin(th) * cos(ph), cos(th), -sin(th) * sin(ph)));
    // look mostly across the hole at the far part of the ring ahead (the donut fills the picture, its near lines
    // streak past at the edge), a little along the track (you feel the curves)
    vec3 ahead = vec3(cos(ph + 1.3), 0.0, sin(ph + 1.3));
    vec3 fwP = normalize(0.35 * T + normalize(ahead - roP));

    // blend the two cameras: position, look direction and up; then square the frame up again
    float e = smoothstep(0.0, 1.0, fly);
    vec3 ro = mix(roO, roP, e);
    // (the look direction via a blended target point: halfway, the camera still looks at the shape)
    vec3 fw = normalize(mix(vec3(0.0, -0.1, 0.0) * M, roP + fwP, e) - ro);
    vec3 up = mix(upO, N, e);
    vec3 rt = cross(fw, up);
    rt = dot(rt, rt) > 1e-6 ? normalize(rt) : normalize(cross(fw, vec3(0.3, 1.0, 0.1)));
    up = cross(rt, fw);
    vec3 rd = normalize(p.x * rt + p.y * up + mix(1.25, 0.85, e) * fw);   // flying: a wider lens, more speed

    // the funnel's strength: per shape, and it fades out as the camera starts flying (the path runs through
    // the hole, where the funnel's rim would be a wall in front of the lens)
    float fv = funnel * mix(funnelFor(kA), funnelFor(kB), f) * (1.0 - smoothstep(0.15, 0.6, fly));

    // only walk where the shapes can be: inside a sphere round the centre (bigger if the funnel reaches deeper).
    // The camera may be inside it (flying): then the walk starts at the camera.
    float Rb = fv > 0.01 ? max(1.85, funnelDepth + 0.1) : 1.85;
    float bc = dot(ro, rd), cc = dot(ro, ro) - Rb * Rb, disc = bc * bc - cc;
    vec3 col = vec3(0.0);
    float mind = 10.0;                     // how close the ray came to any surface: a soft haze round the shape
    if (disc > 0.0) {
        float t = max(-bc - sqrt(disc), 0.02), t1 = -bc + sqrt(disc);
        float tNear = t;
        int hits = 0;
        int on = 0;                        // the surface we are just passing: 1 the shell, 2 the funnel, 0 none
        float pix = length(dFdy(p)) / length(vec3(p, mix(1.25, 0.85, e)));   // one pixel's width at distance 1
        // The walk (sphere tracing on the unsigned distance): step by the distance to the nearest surface; when
        // that is tiny we are on a surface: add its light, hop a little past it and go on to the next crossing.
        // A ray that skims along a surface stays close to it for many hops: on makes that count only once.
        for (int i = 0; i < 80; i++) {
            if (t > t1) break;
            vec3 q = ro + rd * t;
            float sd = morphDist(kA, kB, f, q), ds = abs(sd);
            float df = fv > 0.01 ? abs(funnelDist(q)) : 10.0;
            float d = min(ds, df);
            mind = min(mind, d + max(0.6 - t, 0.0));          // no haze from lines right at the lens
            if (d < 0.0025) {
                int hit = ds <= df ? 1 : 2;
                if (hit == on) { t += 0.04; continue; }
                on = hit;
                float depth = exp(-(t - tNear) * 0.55);       // far side dimmer
                depth *= smoothstep(0.03, 0.22, t);           // flying through the shell: it dissolves at the lens
                float w = clamp(t * 0.8, 0.15, 1.0);          // near the camera: thinner lines
                if (ds <= df) {
                    // the walk stops a hair before the surface, every pixel at another distance: seen at a flat
                    // angle that shifts the lines (rough, stepped edges). So slide along the ray onto the surface.
                    vec3 g = shellSlope(kA, kB, f, q);
                    float gr = dot(g, rd);
                    gr = (gr < 0.0 ? -1.0 : 1.0) * max(abs(gr), 0.03);
                    q += rd * clamp(-sd / gr, -0.05, 0.05);
                    // where the next pixels' rays meet the surface, as steps from q
                    vec3 dx = pix * t * (rt - rd * dot(g, rt) / gr), dy = pix * t * (up - rd * dot(g, up) / gr);
                    vec3 c = shadeShape(kA, q, lv, w, dx, dy);
                    if (f > 0.0) c = mix(c, shadeShape(kB, q, lv, w, dx, dy), f);   // morphing: both line patterns
                    col += c * depth;
                } else col += shadeFunnel(q, lv, fv) * depth;
                if (++hits >= 6) break;
                t += 0.04;
            } else {
                on = 0;
                t += max(d * 0.9, 0.0045);                    // never crawl: 80 steps must reach the far side
            }
        }
    }
    // a faint haze where rays pass close to the shell, and a little light in the middle (less when flying)
    col += colA * 0.05 * glow * exp(-mind * 7.0) * (0.8 + lv) * (1.0 - 0.5 * e);
    col += colB * 0.05 * exp(-length(p) * 3.0) * (1.0 - e);
    col = 1.0 - exp(-col * 1.1);           // soft tone map: overlaps glow instead of clipping
    outColor = vec4(finish(bg + col, p, 0.55), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16p-light-torus",
  title: "16p · Light torus",
  intro: `After a Blender loop of a torus drawn in long-exposure light: a big donut made only of thin glowing lines, the long way and the short way round, turning slowly; through its hole a funnel of rings spirals down to a point.
    shape swaps the torus for a sphere, a tube, a spiral vortex, a trefoil knot, two linked rings or a waving sheet (in between they flow into each other); fly takes the camera on a roller-coaster ride through the hole.
    Loud = brighter lines with longer highlights; the kick makes the shape swell, each beat sends a pulse of light along every line.`,
  frag: FRAG,
  values: {
    shape: 0, speed: 0.7, lines: 56, glow: 1, fly: 0,
    funnel: 1, funnelDepth: 1.7, funnelWidth: 0.5, funnelRings: 18, funnelSpeed: 0.4,
    ...vec3("colA", [0.22, 0.62, 1.0]), ...vec3("colB", [0.35, 1.0, 0.72]), ...vec3("bg", [0.004, 0.016, 0.02]),
  },
  notes: {
    audio: "The level brightens every line and lengthens the highlights' tails (and gives the flying camera a little surge); the bass swells the shape and lifts the sheet's waves; each beat sends a bright band once along all long lines. The spectrum sets each long line's brightness (line number = frequency).",
    shader: `Open Fragment Code. main() picks the shape(s), sets up the camera (outside view and the flight path, blended by fly) and walks each ray through the shape; at every crossing of the shell it adds the light of shadeShape() (the lines) or shadeFunnel() (the rings in the hole).
      shapeDist() holds the seven shapes as distance functions (knot() is the trefoil's cheap two-strand trick); shapeCoords() gives each its surface coordinates u/v and line counts. lineLight() is one line's profile: a sharp core and a soft halo (glow), never thinner than a pixel.
      Controls: shape 0 torus, 1 sphere, 2 tube, 3 vortex, 4 knot, 5 linked rings, 6 wave (in between: a morph; animate it slowly); fly 0 outside, 1 the ride through the hole; lines = how many lines; speed = turning, highlights, flight; funnel = its brightness (0 = off), funnelDepth / funnelWidth / funnelRings / funnelSpeed its form and flow (negative = up).
      Cost: up to 80 steps of one distance function (two while morphing, plus the funnel) per pixel; the knot costs two short lengths per step.`,
  },
  still: 120,
}];
