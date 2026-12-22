// 16y Wireframe N: the Neos N as an impossible figure. The logo is a folded ribbon drawn flat: white fronts, blue
// folds. Here every face is a panel of its own in space, placed so that from one point of view they line up into the
// logo; the camera holds that view, swings away (a glowing wireframe over see-through panels) and comes back.
// Bokeh around it and short digital glitches. One CustomShader_v2.
import { AUDIO_HEAD, LOOK_GLSL, hex, vec3, type Look } from "./look.ts";

// ---- the shape ------------------------------------------------------------------------------------------------
// The polygons of the official logo, tools/tutorial-looks/assets/neos-logo.svg (neos_avatar_negative_dark, from the
// owner; viewBox 0 0 111.73 124.72, y down): white #fff fronts, blue #009fe3 folds, on navy.
const LOGO_WHITE = hex("#ffffff");
const LOGO_BLUE = hex("#009fe3");
const LOGO_NAVY = hex("#26224c"); // neos.io's --color-blue-dark
// The fold: the logo's sides run from a front edge down and to the left by this much (the right stem's fold, 89.03,0
// -> 68.27,15.13).
const FOLD = [68.27 - 89.03, 15.13];
// Each face is a panel. The logo's white D (diagonal and right stem) is cut where they meet, its blue B where the left
// stem's side turns into the diagonal's underside (x 20.75; 20.75,16.275 lies on the diagonal's lower edge), so every
// piece can lie at a depth of its own. plane: a front lies flat at depth z (x split); a fold hinges on its front's edge
// (from, along) and recedes along FOLD.
type Plane = { z: number } | { z: number; hinge: number[]; along: number[] };
const PANELS: { name: string; side: boolean; points: number[][]; plane: Plane }[] = [
  { name: "diagonal", side: false, points: [[9.24, 0], [35.19, 0], [89.03, 76.12], [89.03, 112.82]], plane: { z: 0 } },
  { name: "right stem", side: false, points: [[89.03, 0], [111.73, 0], [111.73, 112.82], [89.03, 112.82]], plane: { z: -0.7 } },
  { name: "left stem", side: false, points: [[20.75, 51.18], [20.75, 109.6], [0, 124.72], [22.7, 124.72], [43.46, 109.6], [43.46, 83.35]], plane: { z: 0.6 } },
  { name: "right stem's fold", side: true, points: [[89.03, 0], [68.27, 15.13], [68.27, 46.77], [89.03, 76.12]], plane: { z: -0.7, hinge: [89.03, 0], along: [0, 1] } },
  { name: "left stem's side", side: true, points: [[9.24, 0], [20.75, 16.275], [20.75, 109.6], [0, 124.72], [0, 6.76]], plane: { z: 0.6, hinge: [20.75, 51.18], along: [0, 1] } },
  { name: "diagonal's underside", side: true, points: [[20.75, 16.275], [89.03, 112.82], [111.73, 112.82], [95.35, 124.72], [72.65, 124.72], [20.75, 51.18]], plane: { z: 0, hinge: [9.24, 0], along: [79.79, 112.82] } },
];
// the scene's units (laterna camera v1): the N 2 high, centred on the origin, y up
const S = 2 / 124.72;
const world = ([x, y]: number[]) => [(x - 111.73 / 2) * S, (124.72 / 2 - y) * S];
const v2 = (p: number[]) => `vec2(${p.map((c) => c.toFixed(5)).join(", ")})`;
const POINTS = PANELS.flatMap((p) => p.points);
const FIRST = PANELS.map((_, k) => PANELS.slice(0, k).reduce((n, p) => n + p.points.length, 0));
const ints = (xs: number[]) => `int[${xs.length}](${xs.join(", ")})`;
const floats = (xs: number[]) => `float[${xs.length}](${xs.map((x) => x.toFixed(4)).join(", ")})`;
const SHAPE = `#define NPOINTS ${POINTS.length}
#define NPANELS ${PANELS.length}
#define MAXPOINTS ${Math.max(...PANELS.map((p) => p.points.length))}
// the logo's points, in the scene's units, panel after panel (${PANELS.map((p) => p.name).join(", ")})
const vec2 LOGO[NPOINTS] = vec2[NPOINTS](${POINTS.map((p) => v2(world(p))).join(", ")});
const int FIRST[NPANELS] = ${ints(FIRST)};
const int COUNT[NPANELS] = ${ints(PANELS.map((p) => p.points.length))};
const bool SIDE[NPANELS] = bool[NPANELS](${PANELS.map((p) => p.side).join(", ")});
// each panel's plane: its depth (x split), and for a fold the hinge (a point and a direction, in the logo's plane)
const float PLANE_Z[NPANELS] = ${floats(PANELS.map((p) => p.plane.z))};
const bool FOLDS[NPANELS] = bool[NPANELS](${PANELS.map((p) => "hinge" in p.plane).join(", ")});
const vec2 HINGE[NPANELS] = vec2[NPANELS](${PANELS.map((p) => v2("hinge" in p.plane ? world(p.plane.hinge) : [0, 0])).join(", ")});
const vec2 ALONG[NPANELS] = vec2[NPANELS](${PANELS.map((p) => v2("hinge" in p.plane ? [p.plane.along[0], -p.plane.along[1]] : [0, 1])).join(", ")});
const vec2 FOLD = ${v2([FOLD[0] * S, -FOLD[1] * S])};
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
UNI float depth;  // range 0.02 0.6
UNI float glow;   // range 0 2
UNI float react;  // range 0 2
UNI float grid;   // range 0 1
UNI float bokeh;  // range 0 1.5
UNI float glitch; // range 0 1
UNI vec3 colA;   // the fronts
UNI vec3 colB;   // the folds, the lines
UNI vec3 colC;   // the accent: pulses, bokeh
UNI vec3 colBg;
` + LOOK_GLSL + CAMERA + `
// ---------------------------------------------------------------------------------------------------------------
// The impossible figure. The logo lies flat in the plane z = 0 (2 high, centred); the magic viewpoint is the point
// MAGIC in front of it (the camera's default: camPos 0 0 7, camTarget 0 0 0, camFov 27). Each face of the logo is a
// panel on a plane of its own: a front lies flat at another depth, a fold hinges on its front's edge and recedes
// backwards. Its outline is the logo's outline carried along the lines of sight from the magic viewpoint onto that
// plane, so from there the panels are exactly the logo, and from anywhere else they show where they really are.
// Each panel is a thin sheet: its back outline lies depth further along the same lines of sight.
// ---------------------------------------------------------------------------------------------------------------
#define MAGIC vec3(0.0, 0.0, 7.0)
#define FLOOR -1.56
` + SHAPE + `
vec3 front[NPOINTS];   // the outlines on their planes
vec3 back[NPOINTS];    // the same, further back on the lines of sight
vec3 normals[NPANELS]; // each panel's plane normal (towards the viewer)
vec3 anchors[NPANELS]; // a point on each panel's plane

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

// where the line of sight from the magic viewpoint through logo point l meets the plane (a, n)
vec3 onPlane(vec2 l, vec3 a, vec3 n)
{
    vec3 sight = vec3(l, 0.0) - MAGIC;
    return MAGIC + sight * dot(a - MAGIC, n) / dot(sight, n);
}

// The panels in space. sep moves them apart (0: all in the logo's plane, the flat logo); thick: the sheets' depth.
// The left stem comes forward, the right stem goes back, the diagonal stays; each fold hinges on its front's edge and
// recedes the more, the larger sep.
void buildPanels(float sep, float thick)
{
    for (int k = 0; k < NPANELS; k++)
    {
        vec3 a = vec3(0.0, 0.0, PLANE_Z[k] * sep);
        vec3 n = vec3(0.0, 0.0, 1.0);
        if (FOLDS[k])
        {
            a = onPlane(HINGE[k], a, n);                                   // the hinge, on its front
            n = normalize(cross(vec3(ALONG[k], 0.0), vec3(FOLD, -0.9 * sep)));
            if (n.z < 0.0) n = -n;
        }
        normals[k] = n;
        anchors[k] = a;
        float h = dot(MAGIC - a, n);                     // the eye's distance to the plane
        float s = (h + thick) / h;                       // the back outline: thick further along each line of sight
        for (int i = FIRST[k]; i < FIRST[k] + COUNT[k]; i++)
        {
            front[i] = onPlane(LOGO[i], a, n);
            back[i] = MAGIC + (front[i] - MAGIC) * s;
        }
    }
}

// The signed distance (negative inside) from logo point l to panel k's outline in the logo's plane.
float panelDistance(vec2 l, int k)
{
    float d = 1e9;
    bool inside = false;
    int first = FIRST[k], cnt = COUNT[k];
    for (int i = 0; i < MAXPOINTS; i++)
    {
        if (i >= cnt) break;
        vec2 a = LOGO[first + i], b = LOGO[first + (i + 1) % cnt];
        vec2 e = b - a, w = l - a;
        vec2 near = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
        d = min(d, dot(near, near));
        if ((a.y > l.y) != (b.y > l.y) && l.x < a.x + (l.y - a.y) * e.x / e.y) inside = !inside;
    }
    return inside ? -sqrt(d) : sqrt(d);
}

// a point on the screen as p (y -0.5..0.5, half of uv) and its depth along the view
vec3 project(vec3 w)
{
    vec3 s = cameraProject(w);
    return vec3(s.xy * 0.5, s.z);
}

// One edge's light at p: a thin core and a soft halo, the part behind a panel dimmer, a beat's pulse running along it.
// zHit: depth of the nearest panel at p; pulse < 0: none.
vec3 edgeLight(vec2 p, vec3 a, vec3 b, float zHit, float px, float pulse, float bright, vec3 col)
{
    if (bright <= 0.0) return vec3(0.0);
    vec3 sa = project(a), sb = project(b);
    vec2 ab = sb.xy - sa.xy;
    float h = clamp(dot(p - sa.xy, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
    float d = length(p - sa.xy - ab * h);
    if (d > px * 40.0) return vec3(0.0);
    float s = h * sa.z / max((1.0 - h) * sb.z + h * sa.z, 1e-5);   // the same point along the edge in 3D (perspective)
    float z = mix(sa.z, sb.z, s);
    float hidden = smoothstep(0.03, 0.12, z - zHit);
    float core = exp(-pow(d / (px * 0.85), 2.0));
    float halo = exp(-d / (px * 7.0)) * 0.16 * glow;
    float fog = exp(-max(z - 5.8, 0.0) * 0.17);              // far edges fade into the haze
    float run = exp(-pow((s - pulse) * 7.0, 2.0)) * step(0.0, pulse);  // the beat's pulse at pulse (0..1) along the edge
    vec3 c = mix(col, colC, run * 0.8) * (1.5 * core + halo) * (bright + run * 1.5);
    c += vec3(0.5) * core * core * bright;                         // a white-hot middle
    return c * fog * mix(1.0, 0.3, hidden);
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
    vec3 col = pick < 0.55 ? colB : pick < 0.8 ? colC : colA * 0.6;
    float tw = 0.6 + 0.4 * sin(time * (0.3 + hash(id + 2.2)) + hv * 20.0);
    return col * disc * tw * mix(0.1, 0.07, layer);
}

// The whole picture at p (before the finish). lv: the level, beatK: the beat as it shows (0..1), lockK: 1 at the lock.
// At the lock the panels are the logo, solid, and the wireframe only glows faintly; turned away the panels are see-through
// and the wireframe is all there.
vec3 scene(vec2 p, float px, float lv, float beatK, float lockK)
{
    vec3 rd = cameraRay(p * 2.0);
    // the room: navy, a little lighter round the figure, a slow haze
    float r = length(p * vec2(0.8, 1.0));
    vec3 col = mix(colBg, colBg * 1.2 + colB * 0.03, exp(-r * r * 3.0));
    col += colB * 0.03 * fbm(p * 2.5 + vec2(time * 0.03, -time * 0.02));
    col += colB * 0.12 * grid * floorGrid(rd);
    if (bokeh > 0.0) col += bokeh * (bokehLayer(p, 0.0, 1.0) + bokehLayer(p, 0.35, 2.0));

    float wire = mix(1.0, 0.015, lockK);                                // how much the wireframe shows
    vec3 lineCol = mix(colB, colA, 0.35);
    // the ghost: the same N three times as big, far behind, only its outlines, dim and soft
    vec3 ghost = vec3(0.0);
    for (int k = 0; k < NPANELS; k++)
    {
        for (int i = 0; i < MAXPOINTS; i++)
        {
            if (i >= COUNT[k]) break;
            int a = FIRST[k] + i, b = FIRST[k] + (i + 1) % COUNT[k];
            vec3 off = vec3(0.0, 0.5, -8.0);
            ghost += edgeLight(p, front[a] * 3.0 + off, front[b] * 3.0 + off, 1e9, px * 2.5, -1.0, 0.2 * (1.0 - lockK), colB);
        }
    }
    col += ghost / (1.0 + ghost * 0.3);

    // the panels: where the ray meets each plane, that point carried back to the logo's plane (along the line of sight
    // from the magic viewpoint) and measured against the panel's outline; drawn far to near
    float tP[NPANELS], cover[NPANELS];
    float zHit = 1e9;
    for (int k = 0; k < NPANELS; k++)
    {
        float den = dot(rd, normals[k]);
        float t = dot(anchors[k] - camPos, normals[k]) / (abs(den) > 1e-6 ? den : 1e-6);
        vec3 hp = camPos + rd * t;
        vec2 l = (MAGIC + (hp - MAGIC) * (MAGIC.z / (MAGIC.z - hp.z))).xy;
        float sd = panelDistance(l, k);
        float aa = length(fwidth(l)) * 0.6 + 1e-5;                          // a pixel, in the logo's units (l is smooth; sd has kinks)
        cover[k] = t > 0.0 ? smoothstep(aa, -aa, sd - aa * 0.7) : 0.0;    // a hair larger: no seams between panels
        tP[k] = t;
        if (cover[k] > 0.5) zHit = min(zHit, t * dot(rd, camFwd));
    }
    float opacity = mix(0.3, 1.0, lockK);
    vec3 light = normalize(vec3(-0.3, 0.6, 1.0));
    float done = 1e10;
    for (int n = 0; n < NPANELS; n++)
    {
        int far = -1;
        float farT = -1.0;
        for (int k = 0; k < NPANELS; k++) if (tP[k] < done && tP[k] > farT) { farT = tP[k]; far = k; }
        if (far < 0) break;
        done = farT;
        float shade = mix(0.8 + 0.25 * max(dot(normals[far], light), 0.0), 1.0, lockK);
        col = mix(col, (SIDE[far] ? colB : colA) * shade, cover[far] * opacity);
    }

    float bright = (0.7 + 0.25 * lv * react) * wire + beatK * 0.6 * (1.0 - 0.5 * lockK);
    float pulse = beatK > 0.0 ? 1.0 - beat : -1.0;
    vec3 lines = vec3(0.0);
    for (int k = 0; k < NPANELS; k++)
    {
        for (int i = 0; i < MAXPOINTS; i++)
        {
            if (i >= COUNT[k]) break;
            int a = FIRST[k] + i, b = FIRST[k] + (i + 1) % COUNT[k];
            lines += edgeLight(p, front[a], front[b], zHit, px, pulse, bright, lineCol);
            lines += edgeLight(p, back[a], back[b], zHit, px, pulse, bright * 0.45 * wire, lineCol);
            lines += edgeLight(p, front[a], back[a], zHit, px, pulse, bright * 0.4 * wire, mix(lineCol, colC, 0.3));
        }
    }
    col += lines / (1.0 + lines * 0.3);                                   // soft shoulder: crossings don't clip hard
    if (bokeh > 0.0) col += bokeh * (1.0 - 0.7 * lockK) * bokehLayer(p, 1.0, 3.0);   // the near layer, in front of the figure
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
    // the lock: how close the camera is to the magic viewpoint (from there the panels form the logo, wherever it looks)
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
    buildPanels(sep, depth);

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
    outColor = vec4(finish(col, p, 0.55), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16y-wireframe-n",
  title: "16y · Wireframe N",
  intro: `The Neos logo as an impossible figure, after the Penrose-triangle sculptures.
    Its white fronts and blue folds are panels at different depths. From one point of view they line up into the logo itself;
    the camera holds that view for three seconds, swings away (a glowing wireframe over see-through panels) and comes back
    every ten. Bokeh drifts around it; short glitches on hits. Loud = a faster drift and brighter lines.`,
  frag: FRAG,
  values: {
    speed: 1, wander: 1, split: 0.7, depth: 0.12, glow: 1, react: 1, grid: 0.5, bokeh: 0.7, glitch: 0.6,
    ...vec3("colA", LOGO_WHITE), ...vec3("colB", LOGO_BLUE), ...vec3("colC", hex("#e9c440")), ...vec3("colBg", LOGO_NAVY),
    camPosX: 0, camPosY: 0, camPosZ: 7, camTargetX: 0, camTargetY: 0, camTargetZ: 0, camRoll: 0, camFov: 27,
  },
  notes: {
    audio: `The level makes the drift faster (loudTime: the level summed over time, so it never jumps back) and the lines brighter;
      energy pushes the panels further apart. A beat flashes the edges and sends a yellow pulse along each, and sets off a glitch (glitch > 0).`,
    shader: `The logo's polygons (PANELS at the top of tools/tutorial-looks/wireframe-n.ts, from the official neos-logo.svg) are six panels:
      three white fronts (diagonal, right stem, left stem) and three blue folds. buildPanels() puts each on a plane of its own: a front flat at
      another depth, a fold hinged on its front's edge and leaning back; the outline is carried there along the lines of sight from the magic
      viewpoint MAGIC (0, 0, 7), so from that one point the panels are exactly the logo. The camera is the laterna camera v1 (camPos, camTarget,
      camRoll, camFov; its default is the magic viewpoint); main() turns it round its target on top of that, in rounds of 10 s: 3.2 s still
      (the logo stands), then a soft swing out and back.
      scene(): the room, floor grid and far bokeh; a ghost N far behind; the panels (each ray meets every plane; the point is carried back to the
      logo's plane and measured against the outline: panelDistance()), drawn far to near, solid at the lock and see-through away from it; then
      every edge (front, back, connecting) as a thin glowing line, faint at the lock.
      Glitches: the picture three times (red, green, blue apart), slices shifted, scanlines; only in those few frames.
      Controls: speed, wander (0 = the logo stays locked, only depth breathes), split (how far apart the panels are), depth (the sheets'
      thickness), glow, react (sound), grid, bokeh, glitch (0 = off), colA (fronts), colB (folds, lines), colC (accent), colBg, the camera's eight.
      Cost: about 90 edges and a ghost of 30 a pixel, most skipped early; six panels a pixel; three times that in a glitch frame.`,
  },
  still: 150,
}];
