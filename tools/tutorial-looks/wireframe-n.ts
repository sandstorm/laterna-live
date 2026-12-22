// 16y Wireframe N: the Neos N as an impossible figure. Its pieces are separate solids at different depths, placed so
// that from one point of view they line up into the logo; the camera holds that view, drifts away and comes back.
// Drawn as glowing wireframes, the logo's gaps in a colour of their own, bokeh around and short digital glitches.
// One CustomShader_v2.
import { AUDIO_HEAD, LOOK_GLSL, NEOS, vec3, type Look } from "./look.ts";

// ---- the shape ------------------------------------------------------------------------------------------------
// The N of shows/showcase/keys-logos/26-key-logo-neoscon/neoscon.png, measured at 3x (the N is 670 x 745 there, y down).
// The left stem and the wide diagonal are one piece in the logo; here the foot is a piece of its own, so it can sit at
// another depth (it meets the diagonal along the cut 535,680 - 435,745: a seam, drawn faintly). The right stem is the
// third piece. Each piece's outline goes round once; prisms (convex parts, for the depth test) name points of it.
const PIECES: { name: string; points: number[][]; seam?: number }[] = [
  // stem and diagonal: the diagonal's top, down its upper edge to the foot, back up its lower edge to the stem's inner
  // corner, down the stem's inner edge, its slanted bottom, up the outer edge, the slanted top. seam: the edge 1 -> 2.
  { name: "body", points: [[55, 0], [535, 680], [435, 745], [125, 310], [125, 660], [0, 745], [0, 40]], seam: 1 },
  // the foot: a slanted wedge at the bottom right. seam: the edge 3 -> 0.
  { name: "foot", points: [[535, 680], [670, 680], [575, 745], [435, 745]], seam: 3 },
  // the right stem: slanted top and bottom
  { name: "stem", points: [[410, 90], [535, 0], [535, 455], [410, 280]] },
];
// the convex parts of the pieces, as indices into all points (body: the diagonal and the stem)
const PRISMS: [number, number[]][] = [[0, [0, 1, 2, 3, 6]], [0, [6, 3, 4, 5]], [1, [7, 8, 9, 10]], [2, [11, 12, 13, 14]]];
// The logo's white gaps, filled with colGap: the counter between the stem and the diagonal (closed at the baseline),
// and the slot between the diagonal and the right stem (closed at the top).
const GAPS: number[][][] = [
  [[125, 310], [435, 745], [125, 745]],
  [[55, 0], [410, 0], [410, 280], [535, 455], [535, 680]],
];
// the scene's units (laterna camera v1): the N 2 high, centred on the origin, y up
const logoPoint = ([x, y]: number[]) => `vec2(${((x - 335) * 2 / 745).toFixed(4)}, ${((372.5 - y) * 2 / 745).toFixed(4)})`;
const POINTS = PIECES.flatMap((p) => p.points);
const FIRST = PIECES.map((_, k) => PIECES.slice(0, k).reduce((n, p) => n + p.points.length, 0));
const glslInts = (xs: number[]) => `int[${xs.length}](${xs.join(", ")})`;
const pad6 = (xs: number[]) => [...xs, ...Array(6 - xs.length).fill(0)];
const SHAPE = `#define NPOINTS ${POINTS.length}
#define NPIECES ${PIECES.length}
const vec2 LOGO[NPOINTS] = vec2[NPOINTS](${POINTS.map(logoPoint).join(", ")});
// each piece's first point in LOGO, its number of points, its seam edge (from that point to the next; -1: none)
const int FIRST[NPIECES] = ${glslInts(FIRST)};
const int COUNT[NPIECES] = ${glslInts(PIECES.map((p) => p.points.length))};
const int SEAM[NPIECES] = ${glslInts(PIECES.map((p) => p.seam ?? -1))};
// the gaps: their points (each padded to 5), their numbers of points
const vec2 GAP[10] = vec2[10](${GAPS.flatMap((g) => [...g, ...Array(5 - g.length).fill(g[0])]).map(logoPoint).join(", ")});
const int GAPCOUNT[2] = ${glslInts(GAPS.map((g) => g.length))};
`;
const SOLIDS = `
// The nearest solid along the ray: the convex parts of the pieces as prisms.
vec4 solidsHit(vec3 ro, vec3 rd)
{
    vec4 h = vec4(1e9, 0.0, 0.0, 1.0), b;
${PRISMS.map(([k, idx]) => `    b = prismHit(ro, rd, ${glslInts(pad6(idx))}, ${idx.length}, ${k});  if (b.x < h.x) h = b;`).join("\n")}
    return h;
}
`;

// The camera every 3D look shares, so a timeline can fly it along a path (copy this block as it is into another look).
export const CAMERA = `
// --- laterna camera v1 ---
// y is up; the subject sits round the origin, about 2 units tall. camPos: where the camera is; camTarget: the point it
// looks at; camRoll: degrees, turns the picture; camFov: the vertical field of view in degrees.
UNI float camPosX;    // range -20 20
UNI float camPosY;    // range -20 20
UNI float camPosZ;    // range -20 20
UNI float camTargetX; // range -10 10
UNI float camTargetY; // range -10 10
UNI float camTargetZ; // range -10 10
UNI float camRoll;    // range -180 180
UNI float camFov;     // range 10 100

vec3 camPos, camFwd, camRight, camUp;
float camTan;   // tan(fov / 2)

void cameraSet(vec3 pos, vec3 target, float rollDeg, float fovDeg)
{
    camPos = pos;
    camFwd = normalize(target - pos);
    vec3 worldUp = abs(camFwd.y) > 0.999 ? vec3(0.0, 0.0, -sign(camFwd.y)) : vec3(0.0, 1.0, 0.0);   // straight up or down
    vec3 r0 = normalize(cross(camFwd, worldUp));
    vec3 u0 = cross(r0, camFwd);
    float roll = radians(rollDeg);
    camRight = r0 * cos(roll) + u0 * sin(roll);
    camUp = u0 * cos(roll) - r0 * sin(roll);
    camTan = tan(radians(fovDeg) * 0.5);
}

// the ray through uv: -1..1 from bottom to top, x the same scale (-aspect..aspect)
vec3 cameraRay(vec2 uv)
{
    return normalize(camFwd + uv.x * camRight * camTan + uv.y * camUp * camTan);
}

// a point in the scene on the screen: xy its uv (as cameraRay takes it), z its depth along camFwd
vec3 cameraProject(vec3 w)
{
    vec3 v = w - camPos;
    float z = dot(v, camFwd);
    return vec3(vec2(dot(v, camRight), dot(v, camUp)) / (z * camTan), z);
}
// --- end camera ---
`;

const FRAG = AUDIO_HEAD + `UNI float loudTime; // hidden: the level summed over time (seconds x level): grows only while there is sound
UNI float speed;  // range 0 2
UNI float wander; // range 0 1
UNI float split;  // range 0 1.5
UNI float depth;  // range 0.1 1.2
UNI float glow;   // range 0 2
UNI float react;  // range 0 2
UNI float grid;   // range 0 1
UNI float bokeh;  // range 0 1.5
UNI float glitch; // range 0 1
UNI float gap;    // range 0 1
UNI vec3 colA;   // the lines
UNI vec3 colB;   // the room's light, the ghost
UNI vec3 colC;   // the accent: pulses, bokeh
UNI vec3 colGap; // the logo's gaps
UNI vec3 colBg;
` + LOOK_GLSL + CAMERA + `
// ---------------------------------------------------------------------------------------------------------------
// The impossible figure. The logo lies flat in the plane z = 0 (2 high, centred); the magic viewpoint is the point
// MAGIC in front of it (the camera's default: camPos 0 0 7, camTarget 0 0 0, camFov 27). Each piece gets a plane of
// its own at another depth and tilt, and its outline is the logo's outline carried along the lines of sight from the
// magic viewpoint onto that plane. It is then extruded backwards along the same lines of sight: from the magic
// viewpoint each solid covers exactly its part of the logo, front and back edges on top of each other, and from
// anywhere else it shows where it really is. The gaps are flat panels further back, carried the same way.
// ---------------------------------------------------------------------------------------------------------------
#define MAGIC vec3(0.0, 0.0, 7.0)
#define FLOOR -1.56
` + SHAPE + `
vec3 front[NPOINTS];   // the outlines on their planes
vec3 back[NPOINTS];    // the same, further back on the lines of sight
vec3 normals[NPIECES]; // each piece's plane normal (towards the viewer)
float gapZ[2];         // the gap panels' depths

// Where the ray first enters the convex part idx (cnt points) of piece k: x = t, yzw = the face's normal; t = 1e9 if it
// misses. Every face is a half-space (outward normal m, a point on it); the ray is inside all of them between tIn and tOut.
vec4 prismHit(vec3 ro, vec3 rd, int idx[6], int cnt, int k)
{
    vec3 n = normals[k];
    float tIn = 0.0, tOut = 1e9;
    vec3 nIn = n;
    vec3 centre = vec3(0.0);
    for (int i = 0; i < 6; i++) { if (i >= cnt) break; centre += (front[idx[i]] + back[idx[i]]) * 0.5; }
    centre /= float(cnt);
    for (int f = 0; f < 8; f++)
    {
        if (f >= cnt + 2) break;
        vec3 m, p0;
        if (f == 0) { m = n; p0 = front[idx[0]]; }
        else if (f == 1) { m = -n; p0 = back[idx[0]]; }
        else
        {
            int i = idx[f - 2], j = idx[(f - 1) % cnt];
            m = normalize(cross(front[j] - front[i], back[i] - front[i]));
            p0 = front[i];
            if (dot(centre - p0, m) > 0.0) m = -m;
        }
        float den = dot(rd, m), num = dot(p0 - ro, m);
        if (abs(den) < 1e-6) { if (num < 0.0) return vec4(1e9, n); continue; }
        float t = num / den;
        if (den < 0.0) { if (t > tIn) { tIn = t; nIn = m; } }
        else tOut = min(tOut, t);
    }
    return tIn < tOut ? vec4(tIn, nIn) : vec4(1e9, n);
}
` + SOLIDS + `
// The drift: the camera's position turned round its target, by yaw (round the vertical) and pitch (up). 0, 0: unchanged.
vec3 orbit(vec3 pos, vec3 target, float yaw, float pitch)
{
    vec3 v = pos - target;
    v = vec3(cos(yaw) * v.x + sin(yaw) * v.z, v.y, -sin(yaw) * v.x + cos(yaw) * v.z);
    vec3 axis = cross(v, vec3(0.0, 1.0, 0.0));
    if (dot(axis, axis) > 1e-8)
    {
        axis = normalize(axis);   // Rodrigues: v turned round axis by pitch
        v = v * cos(pitch) + cross(axis, v) * sin(pitch) + axis * dot(axis, v) * (1.0 - cos(pitch));
    }
    return target + v;
}

// The pieces in space. sep moves them apart in depth (and tilts them): 0 = all in the logo's plane, a flat N.
// The body (stem and diagonal) leans back towards its foot; the foot comes forward, in front of where the diagonal ends;
// the right stem goes far behind, though in the logo it sits beside the diagonal's top. thick: how deep the solids are.
void buildPieces(float sep, float thick)
{
    vec3 q[NPIECES];
    q[0] = vec3(0.0);                    normals[0] = normalize(vec3(0.12 * sep, -0.4 * sep, 1.0));
    q[1] = vec3(0.0, 0.0, 1.0 * sep);    normals[1] = normalize(vec3(-0.2 * sep, 0.15 * sep, 1.0));
    q[2] = vec3(0.0, 0.0, -1.2 * sep);   normals[2] = normalize(vec3(0.25 * sep, 0.1 * sep, 1.0));
    for (int k = 0; k < NPIECES; k++)
    {
        float h = dot(MAGIC - q[k], normals[k]);            // the eye's distance to the piece's plane
        float s = (h + thick) / h;                          // the back face: thick further along each line of sight
        for (int i = FIRST[k]; i < FIRST[k] + COUNT[k]; i++)
        {
            vec3 sight = vec3(LOGO[i], 0.0) - MAGIC;
            float t = dot(q[k] - MAGIC, normals[k]) / dot(sight, normals[k]);
            front[i] = MAGIC + t * sight;
            back[i] = MAGIC + (front[i] - MAGIC) * s;
        }
    }
    gapZ[0] = -1.8 * sep - thick;
    gapZ[1] = -1.5 * sep - thick;
}

// a point on the screen as p (y -0.5..0.5, half of uv) and its depth along the view
vec3 project(vec3 w)
{
    vec3 s = cameraProject(w);
    return vec3(s.xy * 0.5, s.z);
}

// One edge's light at p: a thin core and a soft halo, the hidden part dimmer, a beat's pulse running along it.
// zHit: depth of the nearest solid at p; pulse < 0: none.
vec3 edgeLight(vec2 p, vec3 a, vec3 b, float zHit, float px, float pulse, float bright, vec3 col)
{
    vec3 sa = project(a), sb = project(b);
    vec2 ab = sb.xy - sa.xy;
    float h = clamp(dot(p - sa.xy, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
    float d = length(p - sa.xy - ab * h);
    if (d > px * 40.0 || bright <= 0.0) return vec3(0.0);
    float s = h * sa.z / max((1.0 - h) * sb.z + h * sa.z, 1e-5);   // the same point along the edge in 3D (perspective)
    float z = mix(sa.z, sb.z, s);
    float hidden = smoothstep(0.03, 0.12, z - zHit);
    float core = exp(-pow(d / (px * 0.85), 2.0));
    float halo = exp(-d / (px * 7.0)) * 0.16 * glow;
    float fog = exp(-max(z - 5.8, 0.0) * 0.17);              // far edges fade into the haze
    float run = exp(-pow((s - pulse) * 7.0, 2.0)) * step(0.0, pulse);  // the beat's pulse at pulse (0..1) along the edge
    vec3 c = mix(col, colC, run * 0.8) * (1.5 * core + halo) * (bright + run * 1.5);
    c += vec3(0.5) * core * core * bright;                         // a white-hot middle
    return c * fog * mix(1.0, 0.16, hidden);
}

// The logo's gaps: where the ray meets gap panel g, carried back along the line of sight from the magic viewpoint into
// the logo's plane, inside the gap's outline? x: how much (soft edge, aa wide), y: the distance inside (logo units),
// z: the ray's t there.
vec3 gapAt(vec3 ro, vec3 rd, int g, float aa)
{
    float t = (gapZ[g] - ro.z) / (abs(rd.z) > 1e-5 ? rd.z : 1e-5);
    if (t <= 0.0) return vec3(0.0, 0.0, 1e9);
    vec3 hp = ro + t * rd;
    vec2 l = (MAGIC + (hp - MAGIC) * (MAGIC.z / (MAGIC.z - hp.z))).xy;
    // the signed distance to a polygon (negative inside): the nearest edge, and crossings for inside / outside
    float d = 1e9;
    bool inside = false;
    int cnt = GAPCOUNT[g];
    for (int i = 0; i < 5; i++)
    {
        if (i >= cnt) break;
        vec2 a = GAP[g * 5 + i], b = GAP[g * 5 + (i + 1) % cnt];
        vec2 e = b - a, w = l - a;
        vec2 near = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
        d = min(d, dot(near, near));
        if ((a.y > l.y) != (b.y > l.y) && l.x < a.x + (l.y - a.y) * e.x / e.y) inside = !inside;
    }
    float sd = inside ? -sqrt(d) : sqrt(d);
    return vec3(smoothstep(aa, -aa, sd), max(-sd, 0.0), t);
}

// The faint grid on the floor (y = FLOOR) under the figure, by the ray from the camera. No branch: fwidth stays valid.
float floorGrid(vec3 rd)
{
    float t = (FLOOR - camPos.y) / min(rd.y, -1e-3);
    vec2 g2 = (camPos + rd * max(t, 0.0)).xz * 1.5;
    vec2 g = abs(fract(g2 + 0.5) - 0.5) / (fwidth(g2) + 1e-4);
    float line = 1.0 - clamp(min(g.x, g.y), 0.0, 1.0);
    return line * step(rd.y, -1e-3) * exp(-max(t - 3.0, 0.0) * 0.22) * smoothstep(18.0, 6.0, t);
}

// Bokeh: soft out-of-focus discs drifting on layers. Layer far (0) small and sharp-ish, near (1) big and blurry;
// each layer shifts with the camera by its depth (parallax). One disc per cell at most.
vec3 bokehLayer(vec2 p, float layer, float seed)
{
    float cell = mix(0.16, 0.5, layer);
    vec2 drift = vec2(time * 0.012 * (1.0 + layer), sin(time * 0.05 + seed) * 0.03);
    vec2 par = -camPos.xy * mix(0.015, 0.11, layer);
    vec2 q = (p + drift + par) / cell + seed * 17.0;
    vec2 id = floor(q), f = fract(q) - 0.5;
    float hv = hash(id + seed);
    if (hv < mix(0.45, 0.8, layer)) return vec3(0.0);                // only some cells have a disc
    float r = mix(0.12, 0.38, hash(id + 3.1));
    vec2 c = (vec2(hash(id + 1.7), hash(id + 9.2)) - 0.5) * (1.0 - 2.0 * r);
    float d = length(f - c) / r;
    float blur = mix(0.12, 0.45, layer);
    float disc = smoothstep(1.0, 1.0 - blur, d);
    disc *= 0.65 + 0.35 * smoothstep(0.5, 0.95, d);                    // a brighter rim, as a lens draws it
    float pick = hash(id + 5.5);
    vec3 col = pick < 0.5 ? colA : pick < 0.75 ? colC : colB * 2.5;
    float tw = 0.6 + 0.4 * sin(time * (0.3 + hash(id + 2.2)) + hv * 20.0);
    return col * disc * tw * mix(0.1, 0.07, layer);
}

// The whole picture at p (before the finish). lv: the level, beatK: the beat as it shows (0..1), lockK: 1 at the lock.
// At the lock the logo must read: the front faces fill, the gaps glow in colGap, the back and connecting edges, the
// ghost and the near bokeh step back. Turned away, the wireframe is all there.
vec3 scene(vec2 p, float px, float lv, float beatK, float lockK)
{
    vec3 rd = cameraRay(p * 2.0);
    // the room: navy to royal blue, brighter round the figure, a slow haze
    float r = length(p * vec2(0.8, 1.0));
    vec3 col = mix(colBg, colB * 0.35, exp(-r * r * 3.0));
    col += colB * 0.06 * fbm(p * 2.5 + vec2(time * 0.03, -time * 0.02));
    col += colA * 0.16 * grid * floorGrid(rd);
    if (bokeh > 0.0) col += bokeh * (bokehLayer(p, 0.0, 1.0) + bokehLayer(p, 0.35, 2.0));

    vec3 lines = vec3(0.0);
    float wire = 1.0 - 0.85 * lockK;                                   // the edges that only matter turned away
    // the ghost: the same N three times as big, far behind, only its front outlines, dim and soft (no hidden lines)
    for (int k = 0; k < NPIECES; k++)
    {
        for (int i = 0; i < 7; i++)
        {
            if (i >= COUNT[k]) break;
            int a = FIRST[k] + i, b = FIRST[k] + (i + 1) % COUNT[k];
            vec3 off = vec3(0.0, 0.5, -8.0);
            lines += edgeLight(p, front[a] * 3.0 + off, front[b] * 3.0 + off, 1e9, px * 2.5, -1.0, 0.22 * wire, colB * 1.6 + colA * 0.2);
        }
    }

    vec4 hit = solidsHit(camPos, rd);
    float zHit = hit.x * dot(rd, camFwd);
    // the gaps, behind the solids (seen dimmed through them); fainter turned away, where they are panels far behind
    float aa = px * 3.5;
    for (int g = 0; g < 2; g++)
    {
        vec3 gp = gapAt(camPos, rd, g, aa);
        if (gp.x <= 0.0) continue;
        float shade = 0.8 + 0.2 * exp(-gp.y / 0.06);                    // a little brighter along its rim
        col = mix(col, colGap * shade, gp.x * gap * (0.5 + 0.5 * lockK) * (gp.z > hit.x ? 0.25 : 1.0));
    }
    if (hit.x < 1e8)
    {
        // the solids: faint glass, brighter where a face turns away (rim); their front faces fill at the lock
        float facing = abs(dot(rd, hit.yzw));
        bool frontFace = false;
        for (int k = 0; k < NPIECES; k++) frontFace = frontFace || dot(hit.yzw, normals[k]) > 0.9999;
        col += colA * (0.035 + 0.1 * pow(1.0 - facing, 3.0));
        if (frontFace) col = mix(col, colA * 0.55, 0.55 * lockK);
    }
    float bright = (0.7 + 0.25 * lv * react) * (1.0 + 0.35 * lockK) + beatK * 0.6;
    float pulse = beatK > 0.0 ? 1.0 - beat : -1.0;
    for (int k = 0; k < NPIECES; k++)
    {
        for (int i = 0; i < 7; i++)
        {
            if (i >= COUNT[k]) break;
            int a = FIRST[k] + i, b = FIRST[k] + (i + 1) % COUNT[k];
            float outline = i == SEAM[k] ? 0.4 * wire : 1.0;            // the seam is no edge of the logo
            lines += edgeLight(p, front[a], front[b], zHit, px, pulse, bright * outline, colA);
            lines += edgeLight(p, back[a], back[b], zHit, px, pulse, bright * 0.55 * wire * outline, colA);
            lines += edgeLight(p, front[a], back[a], zHit, px, pulse, bright * 0.5 * wire, mix(colA, colC, 0.3));
        }
    }
    col += lines;
    if (bokeh > 0.0) col += bokeh * (1.0 - 0.6 * lockK) * bokehLayer(p, 1.0, 3.0);   // the near layer, in front of the figure
    return col;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float px = fwidth(p.y);
    float lv = clamp(level, 0.0, 1.5);

    // The camera: the standard one (camPos, camTarget, camRoll, camFov) and the drift on top of it, turning it round its
    // target. The drift runs in rounds of 10 s (at speed 1; faster while loud): the first 3.2 s it is 0 (from the magic
    // viewpoint the logo stands still), then it swings out and back, softly, each round to another side.
    // wander 0: the standard camera as it is.
    float rounds = speed * (time + react * 0.8 * loudTime) / 10.0 + 0.88;
    float rnd = floor(rounds), ph = fract(rounds);
    float k = clamp((ph - 0.32) / 0.68, 0.0, 1.0);
    float swing = pow(sin(3.14159 * k), 2.0);
    float side = hash1(rnd) < 0.5 ? -1.0 : 1.0;
    float yaw = wander * 0.75 * side * (0.7 + 0.3 * hash1(rnd + 5.0)) * swing;
    float pitch = wander * 0.3 * (0.4 + 0.6 * hash1(rnd + 9.0)) * swing;
    vec3 pos = vec3(camPosX, camPosY, camPosZ), target = vec3(camTargetX, camTargetY, camTargetZ);
    cameraSet(orbit(pos, target, yaw, pitch), target, camRoll, camFov);
    // the lock: how close the camera is to the magic viewpoint (from there the pieces form the logo, wherever it looks)
    vec3 off = camPos - MAGIC;
    float lockK = exp(-dot(off, off) / 0.1);
    float atMagic = step(dot(pos - MAGIC, pos - MAGIC), 0.1);        // the standard camera sits at the magic viewpoint

    // glitches: rare without sound, on every third beat or so with it, and once as the figure locks. Each lasts 4 frames
    // at most. A beat is known by its start (beat falls from 1 to 0 in 0.5 s), so all its frames draw the same lot.
    float slot = floor(time * 12.5);
    float g = step(0.985 - 0.02 * lv * react, hash1(slot));
    float beatId = floor((time - (1.0 - beat) * 0.5) * 10.0);
    g = max(g, step(0.88, beat) * step(hash1(beatId + 7.0), 0.35 * react));
    g = max(g, step(ph, 0.007 * speed) * step(0.01, wander) * atMagic);
    g *= glitch;
    // the depth breathes; with wander 0 that and the bokeh's parallax are all that moves
    float sep = split * (1.0 + 0.18 * sin(time * 0.37) + 0.15 * clamp(energy, 0.0, 1.0) * react);
    buildPieces(sep, depth);

    float beatK = clamp(beat * react, 0.0, 1.0);
    vec3 col;
    if (g > 0.0)
    {
        // horizontal slices shifted, the colours split
        float band = floor(p.y * 22.0 + hash1(slot) * 5.0);
        float sh = step(0.72, hash(vec2(band, slot))) * (hash(vec2(slot, band)) - 0.5) * 0.07 * g;
        vec2 q = p + vec2(sh + (hash1(slot + 3.0) - 0.5) * 0.01 * g, 0.0);   // the slices, and the whole picture jitters
        vec2 split2 = vec2(0.006 * g, 0.0);
        col = vec3(scene(q + split2, px, lv, beatK, lockK).r, scene(q, px, lv, beatK, lockK).g, scene(q - split2, px, lv, beatK, lockK).b);
        col *= 1.0 - 0.22 * g * step(0.5, fract(tc.y * 160.0 + slot * 0.37));   // scanlines
    }
    else
    {
        col = scene(p, px, lv, beatK, lockK);
    }
    col = col / (1.0 + col * 0.3);                                  // soft shoulder: crossings don't clip hard
    outColor = vec4(finish(col, p, 0.55), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16y-wireframe-n",
  title: "16y · Wireframe N",
  intro: `The Neos N as an impossible figure, after the Penrose-triangle sculptures.
    Its pieces are glowing wireframe solids at different depths. From one point of view they line up into the logo, its gaps
    lit in a colour of their own; the camera holds that view for three seconds, swings away to show the separate pieces, and
    comes back every ten. Bokeh drifts in the neos colours around it; short glitches on hits. Loud = a faster drift and brighter lines.`,
  frag: FRAG,
  values: {
    speed: 1, wander: 1, split: 0.7, depth: 0.44, glow: 1, react: 1, grid: 0.6, bokeh: 0.8, glitch: 0.6, gap: 0.85,
    ...vec3("colA", NEOS.cyan), ...vec3("colB", NEOS.blue), ...vec3("colC", NEOS.yellow), ...vec3("colGap", NEOS.yellow),
    ...vec3("colBg", NEOS.navy.map((c) => c * 0.3)),
    camPosX: 0, camPosY: 0, camPosZ: 7, camTargetX: 0, camTargetY: 0, camTargetZ: 0, camRoll: 0, camFov: 27,
  },
  notes: {
    audio: `The level makes the drift faster (loudTime: the level summed over time, so it never jumps back) and the lines brighter;
      energy pushes the pieces further apart. A beat flashes the edges and sends a yellow pulse along each, and sets off a glitch (glitch > 0).`,
    shader: `The logo's outline (measured on the NeosCon logo) is three pieces: stem and diagonal, the foot, the right stem (PIECES, at the top of the
      file). buildPieces() carries each along the lines of sight from the magic viewpoint MAGIC (0, 0, 7) onto a plane of its own, at another depth
      and tilt, and extrudes it backwards along the same lines: from that one point the pieces cover the logo exactly, from anywhere else they
      come apart. The logo's gaps (GAPS) are flat panels further back, filled with colGap (gapAt()). The camera is the laterna camera v1
      (camPos, camTarget, camRoll, camFov; its default is the magic viewpoint); main() turns it round its target on top of that, in rounds of
      10 s: 3.2 s still (the logo stands), then a soft swing out and back.
      scene(): the room, floor grid and far bokeh; a ghost N far behind; the gaps; the solids hit by the pixel's ray (prismHit: a convex solid as
      half-spaces) give the depth of the nearest face, so edges behind it are drawn dimmer; then every edge as a thin glowing line. At the lock the
      front faces fill and the back and connecting edges, the ghost and the near bokeh step back, so the logo reads.
      Glitches: the picture three times (red, green, blue apart), slices shifted, scanlines; only in those few frames.
      Controls: speed, wander (0 = the logo stays locked, only depth breathes), split (depth between the pieces), depth (thickness), glow,
      react (sound), grid, bokeh, glitch (0 = off), gap (0 = off), colA (lines), colB (light), colC (accent), colGap, colBg, the camera's eight.
      Cost: 45 edges and a ghost of 15 a pixel, a few multiplications each, most skipped early; four solids and two gaps per pixel; three times that in a glitch frame.`,
  },
  still: 150,
}];
