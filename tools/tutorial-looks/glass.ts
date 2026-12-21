// Glass, two looks after Blender glass renders: 16s glass cables (thick clear tubes bending a glowing room behind
// them), 16u fluted glass (a reeded panel in front of moving colour).
// Each is one CustomShader_v2 (see look.ts for the frame around it). None needs a logo.
import { AUDIO_HEAD, LOOK_GLSL, NEOS, SAND, vec3, type Look } from "./look.ts";

// ---- 16s glass cables -----------------------------------------------------------------------------------------

const CABLES_FRAG = AUDIO_HEAD + `UNI float cables;  // range 3 12
UNI float thick;   // range 0.4 2
UNI float speed;   // range 0 2
UNI float bend;    // range 0 2
UNI float glow;    // range 0.2 2
UNI vec3 colA;     // color
UNI vec3 colB;     // color
UNI vec3 colC;     // color
UNI vec3 bg;       // color
` + LOOK_GLSL + `
// THE IDEA
// Glass is invisible by itself: you see it only by what it does to the things behind it. So first we need something
// behind it worth bending: backdrop(), soft glowing colour blobs and small bokeh dots in a dark room.
// In front, thick glass tubes. Each tube is a wave across the frame (two sines, in its own turned frame). For a pixel
// we measure its distance d to the tube's centre line; s = d / radius says where it lies on the round cross-section
// (-1 one edge, 0 the middle, +1 the other edge). A glass rod is a cylinder lens: it shows the world behind it
// magnified and flipped across its axis. So inside the tube we look up backdrop() not at the pixel but on the other
// side of the centre line, further out (bend). Red and blue bend a little differently: two lookups, green between,
// colour fringes (dispersion). Then the surface: Fresnel (glass mirrors more where we see it edge-on, so its rims are
// bright and its face is clear), a sharp white highlight from a light above, a thin back light on the lower rim, a
// soft caustic inside. Tubes are drawn far to near; a tube also bends the tubes behind it (backTubes()).

// cheap hashes without sin (after Dave Hoskins): they run for every tube in every pixel, so they must cost little
float hc(float n) { n = fract(n * 0.1031 + 0.137); n *= n + 33.33; n *= n + n; return fract(n); }
float hc2(vec2 q) { vec3 p3 = fract(vec3(q.xyx) * 0.1031); p3 += dot(p3, p3.yzx + 33.33); return fract((p3.x + p3.y) * p3.z); }

float gT;          // time for the waves (speed, nudged on by the bass)
float gBass;       // the bass, for the tube thickness
float gLevel;      // the level, clamped
float gBand[6];    // six spectrum bands, read once per pixel (backdrop() runs up to three times a pixel)

// the room behind the glass: six soft colour blobs on slow loops, each one band of the spectrum, and a sprinkle of
// small bokeh dots. The level makes all of it glow brighter.
vec3 backdrop(vec2 q)
{
    float t = time * speed * 0.16;
    vec3 col = bg * (1.0 + 0.6 * smoothstep(0.6, -0.4, q.y));            // a little lighter towards the bottom
    float lv = gLevel;
    for (int i = 0; i < 6; i++)
    {
        float fi = float(i);
        vec2 c = vec2(sin(t * (0.7 + 0.21 * fi) + fi * 2.4) * 0.62 * aspect * 0.5,
                      cos(t * (0.55 + 0.17 * fi) + fi * 1.7) * 0.36);
        float b = gBand[i];
        float r = (0.16 + 0.09 * hc(fi + 3.0)) * (1.0 + 0.4 * b);
        vec3 bc = i == 0 || i == 3 ? colA : i == 1 || i == 4 ? colB : colC;
        if (i == 5) bc = mix(colA, colB, 0.5) * 1.1;                       // a sixth colour between the first two (cyan-ish)
        float k = exp(-dot(q - c, q - c) / (r * r));
        col += bc * k * glow * (0.85 + 0.5 * b + 0.3 * lv);
    }
    // bokeh: one small soft dot per grid cell (most cells empty), drifting up slowly, twinkling, brighter when loud.
    // Small bright details make refraction readable: you see them jump, stretch and split inside the glass.
    vec2 g = q * 7.0 + vec2(0.0, -time * speed * 0.15);
    vec2 id = floor(g);
    float h = hc2(id + 0.5);
    vec2 o = fract(g) - 0.5 - (vec2(fract(h * 13.7), fract(h * 71.3)) - 0.5) * 0.5;
    float dot1 = smoothstep(0.17, 0.02, length(o)) * step(0.62, h);
    col += mix(colA, vec3(1.0), 0.5) * dot1 * (0.12 + 0.25 * lv) * glow * (0.5 + 0.5 * sin(time * 1.3 + h * 40.0));
    return col;
}

// tube fi at point q (z: 0 far .. 1 near). Returns x = d, the signed distance to its centre line; y = its radius;
// zw = the unit direction across the tube, in frame coordinates. along: the position along the tube (for the glint).
vec4 tube(float fi, vec2 q, float z, out float along)
{
    float ang = (hc(fi * 11.3) - 0.5) * 1.9;                          // each tube at its own angle
    float ca = cos(ang), sa = sin(ang);
    vec2 r = vec2(ca * q.x + sa * q.y, -sa * q.x + ca * q.y);
    float base = (hc(fi * 13.7) - 0.5) * 0.8;
    float k1 = 1.6 + 1.4 * hc(fi * 3.1), k2 = 3.2 + 2.0 * hc(fi * 5.7);
    float p1 = 6.2832 * hc(fi * 7.3), p2 = 6.2832 * hc(fi * 9.1);
    float s1 = 0.4 + 0.4 * hc(fi * 2.3), s2 = 0.5 + 0.5 * hc(fi * 4.9);
    float a1 = 0.10 + 0.12 * hc(fi * 1.7), a2 = 0.035;
    float t = gT * mix(0.6, 1.0, z);
    float y = a1 * sin(k1 * r.x + p1 + t * s1) + a2 * sin(k2 * r.x + p2 - t * s2);
    float dy = a1 * k1 * cos(k1 * r.x + p1 + t * s1) + a2 * k2 * cos(k2 * r.x + p2 - t * s2);
    float len = sqrt(1.0 + dy * dy);
    float d = (r.y - base - y) / len;                                    // divide by the slope: distance across
    vec2 nq = vec2(-dy, 1.0) / len;                                      // across, in the turned frame
    vec2 across = vec2(ca * nq.x - sa * nq.y, sa * nq.x + ca * nq.y);
    float rad = thick * (0.03 + 0.03 * hc(fi * 17.9)) * mix(0.55, 1.15, z) * (1.0 + 0.18 * gBass);
    along = r.x;
    return vec4(d, rad, across);
}

// the tubes behind tube n, at point q, simplified: lightly tinted, bright rims, the highlight line; no refraction of
// their own. seen: the backdrop there. Returns the colour and its cover.
vec4 backTubes(vec2 q, int n, vec3 seen)
{
    vec4 acc = vec4(0.0);
    for (int i = 0; i < 12; i++)
    {
        if (i >= n) break;
        float fi = float(i);
        float along;
        vec4 tb = tube(fi, q, (fi + 0.5) / cables, along);
        float s = tb.x / tb.y;
        if (abs(s) >= 1.0) continue;
        float nz = sqrt(1.0 - s * s);
        vec3 c = seen * vec3(0.8, 0.9, 1.0) * 0.8
               + vec3(0.9, 0.95, 1.0) * (0.5 * pow(1.0 - nz, 3.0) + 0.6 * exp(-pow((s * sign(tb.w) - 0.55) / 0.08, 2.0)));
        float a = smoothstep(1.0, 0.9, abs(s));
        acc = vec4(mix(acc.rgb, c, a), max(acc.a, a));
    }
    return acc;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    for (int i = 0; i < 6; i++) gBand[i] = spectrum(float(i) / 5.0);
    gBass = bass;
    gLevel = clamp(level, 0.0, 1.5);
    gT = time * speed + 0.3 * bass;
    float lv = gLevel;

    vec3 col = backdrop(p);
    int n = int(cables);
    vec3 L = normalize(vec3(-0.35, 0.8, 0.5));                             // the key light: above, a little left
    vec3 H = normalize(L + vec3(0.0, 0.0, 1.0));                           // half way between it and the eye
    for (int i = 0; i < 12; i++)
    {
        if (i >= n) break;
        float fi = float(i);
        float z = (fi + 0.5) / cables;                                     // 0 far .. 1 near
        float along;
        vec4 tb = tube(fi, p, z, along);
        float d = tb.x, r = tb.y;
        vec2 across = tb.zw;
        float aa = fwidth(d) * 1.2;
        // outside, on the side away from the light: a soft shadow, and in it a thin caustic (light the glass focused)
        float outside = abs(d) - r;
        if (outside > 0.0)
        {
            float away = max(-sign(d) * sign(across.y), 0.0);
            col *= 1.0 - 0.3 * exp(-outside / (r * 0.7)) * away;
            col += col * 0.8 * exp(-pow((outside - r * 0.4) / (r * 0.15), 2.0)) * away;
        }
        float cover = smoothstep(r + aa, r - aa, abs(d));
        if (cover <= 0.0) continue;
        float s = clamp(d / r, -1.0, 1.0);
        float nz = sqrt(max(1.0 - s * s, 0.0));
        // the lens: look at the far side of the centre line (flipped), magnified, stretched hard near the rims
        float bendAmt = s * r * (1.0 + 1.3 * bend) + pow(s, 7.0) * r * 2.5 * bend;
        vec2 centre = p - across * d;                                      // the point on the centre line
        float disp = 0.07 * bend;                                       // dispersion: red bends least, blue most
        vec2 qG = centre - across * bendAmt;
        vec3 bR = backdrop(centre - across * bendAmt * (1.0 - disp));
        vec3 bB = backdrop(centre - across * bendAmt * (1.0 + disp));
        vec3 seen = vec3(bR.r, 0.5 * (bR.g + bB.g), bB.b);                 // two lookups; green halfway between
        // the tubes behind this one, seen through it (bent the same way)
        vec4 bt = backTubes(qG, i, seen);
        seen = mix(seen, bt.rgb, bt.a);
        // absorption: the path through the glass is longest in the middle: a whisper of cool tint there
        vec3 body = seen * mix(vec3(1.0), vec3(0.82, 0.95, 1.0), 0.5 * nz) * 1.08;
        // caustic: the round glass gathers the light from above into a soft bright band in its lower half
        body += seen * 0.7 * exp(-pow((s * -sign(across.y) - 0.55) / 0.18, 2.0));
        // Fresnel (Schlick): 4 % mirror face-on, all mirror at the rim. It mirrors a dark room lit from above
        vec3 N = normalize(vec3(across * s, nz));
        float F = 0.04 + 0.96 * pow(1.0 - nz, 5.0);
        vec3 env = mix(bg * 2.0, vec3(0.75, 0.82, 0.95), smoothstep(-0.2, 0.8, N.y)) + (colA + colB) * 0.15 * glow;
        vec3 glassCol = mix(body, env, F);
        // a dark line just inside the rim: there the glass bends the view so far it sees only the dark edge of the room
        glassCol *= 1.0 - 0.55 * exp(-pow((abs(s) - 0.9) / 0.05, 2.0));
        // the sharp white highlight (the key light mirrored on the round surface), a thin back light on the lower rim
        float spec = pow(max(dot(N, H), 0.0), 90.0);
        float rim = pow(max(dot(N, normalize(vec3(0.4, -0.7, 0.2))), 0.0), 12.0);
        // the glint: on a beat a bright spot runs along every second tube, soft, gone after half a second
        float gpos = mix(-1.1, 1.1, 1.0 - beat) * aspect * 0.5 + (hc(fi * 31.7) - 0.5) * 0.3;
        float glint = beat * step(0.5, hc(fi * 41.3)) * exp(-pow((along - gpos) / 0.12, 2.0));
        glassCol += vec3(1.0) * spec * (1.6 + 1.2 * glint) + vec3(0.85, 0.92, 1.0) * rim * (0.5 + 0.3 * lv);
        glassCol += mix(colA, vec3(1.0), 0.6) * glint * (0.35 * nz + 0.8 * F);
        // far tubes sit a little in the haze of the room
        glassCol = mix(glassCol, col, 0.25 * (1.0 - z));
        col = mix(col, glassCol, cover);
    }
    col = col / (1.0 + 0.7 * max(col - 0.6, 0.0));                         // a soft shoulder: loud light stays coloured
    outColor = vec4(finish(col, p, 0.5), 1.0);
}`;

// ---- 16u fluted glass -----------------------------------------------------------------------------------------

const FLUTED_FRAG = AUDIO_HEAD + `UNI float ribs;    // range 10 90
UNI float bend;    // range 0 2
UNI float speed;   // range 0 2
UNI float blur;    // range 0.5 2
UNI vec3 colA;     // color
UNI vec3 colB;     // color
UNI vec3 colC;     // color
UNI vec3 bg;       // color
` + LOOK_GLSL + `
// THE IDEA
// Behind the glass: a soft, blurred field of coloured blobs (gaussians on slow paths). In front: reeded glass, a row
// of narrow vertical half-cylinders. Each rib is a little lens. Seen through it, its own strip of the background is
// squeezed, shifted and turned round, so the picture breaks into vertical stripes, each holding a compressed slice of
// what lies behind. We do exactly that: find the rib a pixel is in (fract of x * ribs), its position across the rib
// (f, -0.5..0.5), and look up the background at the rib's centre plus f times a slice width that is smaller
// (and negative: turned round) than the rib. Then shading: the round surface is lighter on one side, darker on the
// other, with a thin bright line and a dark line where two ribs meet.

// the background behind the glass: seven soft coloured blobs on slow loops, on a deep near-black navy.
// Each blob takes one band of the spectrum: it brightens and grows when its band is loud.
vec3 scene(vec2 q)
{
    float t = time * speed * 0.18;
    vec3 col = bg;
    for (int i = 0; i < 7; i++)
    {
        float fi = float(i);
        vec2 c = vec2(sin(t * (0.6 + 0.23 * fi) + fi * 2.1) * 0.55 * aspect * 0.55,
                      cos(t * (0.5 + 0.19 * fi) + fi * 1.3) * 0.38);
        float band = spectrum(fi / 6.0);
        float r = (0.11 + 0.09 * hash1(fi + 1.0)) * blur * (1.0 + 0.35 * band + 0.15 * level);
        vec3 bc = fi < 2.5 ? colA : fi < 4.5 ? colB : colC;           // sky blue, teal, mint
        if (i == 6) bc = bg * 0.3;                                      // one dark blob: deep shadow drifting through
        float k = smoothstep(1.0, 0.15, length(q - c) / (r * 1.7));   // soft, but with a body: not a pure gaussian
        col = mix(col, bc * (0.95 + 0.5 * band + 0.35 * level), k * (i == 6 ? 0.85 : 0.9));
    }
    return col;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    // the rib this pixel lies in, and where across it (f: -0.5 left edge .. 0.5 right edge)
    float u = tc.x * ribs;
    float id = floor(u);
    float f = fract(u) - 0.5;
    // how strongly a rib bends: the control, more with the bass; the beat sends a soft wave across the ribs
    float wave = beat * exp(-pow(fract(tc.x - time * 0.35) - 0.5, 2.0) * 30.0);
    float b = bend * (1.0 + 0.6 * bass + 0.8 * wave);
    // the rib's surface: a half cylinder; x across it -1..1, the slope of the surface
    float x = f * 2.0;
    float nz = sqrt(max(1.0 - x * x * 0.85, 0.0));
    // the lens: the background at the rib's centre, plus a slice of it squeezed and turned round, plus a shift that
    // grows towards the edges (the steep glass bends the most). Each colour bends a little differently (dispersion).
    vec2 cen = vec2((id + 0.5) / ribs - 0.5, 0.0) * vec2(aspect, 1.0) + vec2(0.0, p.y);
    float slice = -f * 0.3 * b;                                  // about a third of the frame height squeezed into one rib
    float edge = x * x * x * 0.05 * b;
    vec2 off = vec2(slice + edge, x * 0.012 * b);
    vec3 seen;
    seen.r = scene(cen + off * 1.06).r;
    seen.g = scene(cen + off).g;
    seen.b = scene(cen + off * 0.94).b;
    // a little of the straight view through the middle (the glass is not a perfect lens)
    seen = mix(seen, scene(p), 0.12);
    // shading across the rib: light from the left, the right side of each rib a little darker
    float shade = 0.82 + 0.28 * (-x * 0.5 + 0.5) * nz + 0.08 * nz;
    vec3 col = seen * shade;
    // the edges: a thin bright line on the left of each rib (light caught on the edge), a dark line where ribs meet
    float aa = fwidth(u);
    float bright = smoothstep(0.06 + aa, 0.0, abs(f + 0.42)) ;
    float dark = smoothstep(0.05 + aa, 0.0, 0.5 - abs(f));
    col += vec3(0.9, 0.97, 1.0) * bright * (0.12 + 0.4 * max(max(seen.r, seen.g), seen.b));
    col *= 1.0 - 0.55 * dark;
    // a faint gloss on the glass itself, a broad soft band, moving slowly
    col += vec3(0.6, 0.8, 1.0) * 0.035 * smoothstep(0.3, 0.0, abs(p.x * 0.6 + p.y - 0.25 + 0.2 * sin(time * 0.1)));
    outColor = vec4(finish(col, p, 0.5), 1.0);
}`;

export const LOOKS: Look[] = [
  {
    name: "16s-glass-cables",
    title: "16s · Glass cables",
    intro: `After a Blender loop of glass tubes: thick, clear glass cables swirl through a dark room full of soft coloured light (mint, violet, coral) and small bokeh dots.
      The glass is clear: you see the room through every tube, but magnified, flipped and split into colour fringes, with bright rims, a sharp white highlight and a soft caustic below. Tubes in front bend the ones behind.
      The light blobs follow the spectrum and glow with the level, the bass swells the tubes, a beat sends a soft glint along every second tube. In silence the tubes and the light drift slowly.`,
    frag: CABLES_FRAG,
    values: { cables: 7, thick: 1.0, speed: 0.5, bend: 1.0, glow: 1.0, ...vec3("colA", [0.3, 0.95, 0.72]), ...vec3("colB", [0.5, 0.3, 0.95]), ...vec3("colC", SAND.coral), ...vec3("bg", [0.012, 0.014, 0.04]) },
    notes: {
      audio: "spectrum: each light blob behind the glass is one band, it grows and brightens with it. level: the whole room glows brighter. bass: the tubes swell and move on. beat: a soft glint runs along every second tube.",
      shader: `Open Fragment Code: backdrop() is the room (six blobs, bokeh dots); tube() gives a tube's distance d, radius and the direction across it;
        main() draws the tubes far to near: s = d / radius, the lens (backdrop() looked up on the far side of the centre line, twice: red and blue bend differently),
        backTubes() (the tubes behind, bent the same way), then Fresnel, the dark inner rim line, the highlight (spec), the rim light and the glint.
        cables (how many), thick, speed, bend (how strongly the glass bends), glow (how bright the room is) and the colours colA, colB, colC, bg are SEL controls.`,
    },
    still: 60,
  },
  {
    name: "16u-fluted-glass",
    title: "16u · Fluted glass",
    intro: `After a Blender render of reeded glass: a panel of narrow vertical ribs in front of soft, drifting blobs of sky blue, teal and mint on deep navy.
      Each rib is a small lens and shows its own squeezed, flipped slice of what lies behind, so the picture turns into stripes with shading and thin bright lines.
      The blobs follow the spectrum (each one band) and the level; the bass bends the ribs harder, a beat sends a soft wave across them. In silence the colours flow slowly.`,
    frag: FLUTED_FRAG,
    values: { ribs: 40, bend: 1.0, speed: 0.6, blur: 1.2, ...vec3("colA", NEOS.cyan), ...vec3("colB", [0.1, 0.6, 0.65]), ...vec3("colC", [0.55, 0.9, 0.7]), ...vec3("bg", [0.01, 0.02, 0.05]) },
    notes: {
      audio: "spectrum: each blob behind the glass is one band and brightens and grows with it. level: all brighter. bass: the ribs bend harder. beat: a soft wave runs across the ribs.",
      shader: `Open Fragment Code: scene() is the blurred background (seven gaussian blobs); main() finds the rib (fract of x * ribs) and the place across it (f),
        and looks up scene() at the rib's centre plus a squeezed, turned-round slice (slice) and an edge shift (edge): the lens. Then the shading and the edge lines.
        ribs (how many across), bend (how strongly each rib bends), speed, blur (blob size) and the colours are SEL controls. scene() runs four times a pixel.`,
    },
    still: 60,
  },
];
