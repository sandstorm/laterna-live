// Glass, three looks after Blender glass renders: 16s glass cables (lit tubes swirling through the dark), 16t glass
// spheres (glossy balls in a hexagonal pack), 16u fluted glass (a reeded panel in front of moving colour).
// Each is one CustomShader_v2 (see look.ts for the frame around it). None needs a logo.
import { AUDIO_HEAD, LOOK_GLSL, NEOS, vec3, type Look } from "./look.ts";

// ---- 16s glass cables -----------------------------------------------------------------------------------------

const CABLES_FRAG = AUDIO_HEAD + `UNI float cables;  // range 4 24
UNI float thick;   // range 0.3 2
UNI float sway;    // range 0 2
UNI float speed;   // range 0 2
UNI float glow;    // range 0 3
UNI vec3 light;    // color
UNI vec3 glass;    // color
UNI vec3 bg;       // color
` + LOOK_GLSL + `
// THE IDEA
// Every cable is a wave across the frame: y = a sum of two sines of x, in its own turned coordinate system (so the
// cables cross at different angles). For each pixel and each cable we measure how far the pixel is from the wave's
// centre line. Inside the radius, that distance is a position across the tube's round cross-section: s = -1 at one
// edge, 0 in the middle, +1 at the other edge. From s we know the surface's slope (a normal), and from the normal
// everything glass needs: refraction (look at the background a little off), a sharp highlight, dark rims.
// Cables are drawn from far to near, each over the ones before: depth without a depth buffer.

// the deep background: navy, a few soft clouds of lighter blue drifting, darker towards the bottom
vec3 backdrop(vec2 p)
{
    float n = fbm(p * 1.3 + vec2(time * 0.02 * speed, -time * 0.015 * speed));
    vec3 col = bg * (0.65 + 0.7 * n);
    col += glass * 0.10 * smoothstep(0.45, 0.9, n);
    return col * (1.0 - 0.35 * smoothstep(0.1, -0.6, p.y));
}

// one cable's wave at x: its centre height (x) and its slope (y)
vec2 wave(float x, float fi, float t, float amp)
{
    float k1 = 1.2 + 1.6 * hash1(fi * 3.1), k2 = 2.7 + 2.5 * hash1(fi * 5.7);
    float p1 = 6.2832 * hash1(fi * 7.3), p2 = 6.2832 * hash1(fi * 9.1);
    float s1 = 0.35 + 0.5 * hash1(fi * 2.3), s2 = 0.5 + 0.6 * hash1(fi * 4.9);
    float a1 = amp * (0.12 + 0.14 * hash1(fi * 1.7)), a2 = amp * 0.05;
    float y = a1 * sin(k1 * x + p1 + t * s1) + a2 * sin(k2 * x + p2 - t * s2);
    float dy = a1 * k1 * cos(k1 * x + p1 + t * s1) + a2 * k2 * cos(k2 * x + p2 - t * s2);
    return vec2(y, dy);
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float t = time * speed;
    // bass sways the waves: bigger, and pushed a little further along their way
    float amp = sway * (1.0 + 0.55 * bass);
    t += 0.35 * bass;
    float lv = clamp(level, 0.0, 1.5);

    vec3 col = backdrop(p);
    vec3 halo = vec3(0.0);                      // the light the lit cables throw into the dark around them
    int n = int(cables);
    for (int i = 0; i < 24; i++)
    {
        if (i >= n) break;
        float fi = float(i);
        // depth: i = 0 is far, the last one near. Far cables are thinner, darker, softer, slower.
        float z = (fi + 0.5) / cables;
        float depth = mix(0.35, 1.0, z);
        // each cable runs at its own angle, mostly across the frame
        float ang = (hash1(fi * 11.3) - 0.5) * 1.6;
        float ca = cos(ang), sa = sin(ang);
        vec2 q = vec2(ca * p.x + sa * p.y, -sa * p.x + ca * p.y);
        float base = (hash1(fi * 13.7) - 0.5) * 0.9;
        vec2 w = wave(q.x, fi, t * mix(0.5, 1.0, z), amp);
        // distance to the centre line, measured across the cable (divide by the slope's length)
        float d = (q.y - base - w.x) / sqrt(1.0 + w.y * w.y);
        float r = thick * mix(0.005, 0.026, pow(hash1(fi * 17.9), 0.8)) * mix(0.3, 1.3, z * z);
        float aa = fwidth(d) * (1.0 + 2.5 * (1.0 - z));            // far cables a little blurred
        // a cable thinner than a pixel would break into dots: draw it a pixel wide, but fainter
        float rr = max(r, aa);
        float faint = r / rr;
        // some cables carry light inside, the others are clear glass
        float lit = step(0.45, hash1(fi * 19.3));
        // pulses: bright pieces running along the cable; the beat makes them flare
        float u = q.x * 1.3 - t * (0.6 + 0.6 * hash1(fi * 23.1)) * 1.4 + hash1(fi * 29.0) * 9.0;
        float pulse = pow(0.5 + 0.5 * sin(u * 3.0), 12.0) * (0.25 + 1.8 * beat) + 0.15 * pow(0.5 + 0.5 * sin(u * 0.7 + 1.0), 4.0);
        float inner = lit * (0.35 + 0.9 * lv + pulse * 1.5) * glow * depth;
        // the glow round a lit cable (falls off with the distance, outside the glass)
        halo += light * inner * 0.012 * r / (abs(d) + r * 0.6) * 1.8;
        float cover = smoothstep(rr + aa, rr - aa, abs(d)) * faint;
        if (cover <= 0.0) continue;
        // across the tube: s -1..1, and the round surface's normal (in the turned frame, then back to the frame)
        float s = clamp(d / rr, -1.0, 1.0);
        float nz = sqrt(max(1.0 - s * s, 0.0));
        vec2 nq = vec2(-w.y, 1.0) / sqrt(1.0 + w.y * w.y) * s;          // sideways part of the normal
        vec2 nxy = vec2(ca * nq.x - sa * nq.y, sa * nq.x + ca * nq.y);
        // refraction: the tube is a cylinder lens, it shows the background from a little off, flipped near the rims
        vec3 seen = backdrop(p - nxy * r * 2.2) * 1.1;
        vec3 tube = mix(seen * 1.3, seen * glass * 2.2, 0.4) + glass * 0.05 * nz;   // clear glass: a little lighter, tinted
        // the light inside: brightest in the middle of the cross-section, a thin hot core
        tube += light * inner * (0.55 * nz * nz + 1.6 * exp(-s * s * 18.0));
        // dark rims (the glass is seen edge-on there, it reflects the dark room) and a faint coloured rim light
        float fres = pow(1.0 - nz, 3.0);
        tube = mix(tube, bg * 0.25, fres * 0.75) + glass * 0.25 * fres * (1.0 - fres);
        // a glass rod gathers light on its far side: a soft bright line inside the lower edge (a caustic)
        tube += glass * 0.3 * exp(-pow((s + 0.62) / 0.14, 2.0)) * depth;
        // the sharp white highlight along the upper edge: a light above, mirrored on the round surface
        vec3 N = normalize(vec3(nxy, nz));
        float spec = pow(max(dot(N, normalize(vec3(-0.25, 0.75, 0.6))), 0.0), 30.0);
        tube += vec3(1.0) * spec * 1.7 * depth + vec3(0.8, 0.9, 1.0) * pow(max(N.y, 0.0), 6.0) * 0.12;
        col = mix(col, tube * depth + col * (1.0 - depth) * 0.3, cover);
    }
    col += halo;
    // tone: keep the hot cores from clipping hard
    col = col / (1.0 + 0.25 * max(col - 0.8, 0.0));
    outColor = vec4(finish(col, p, 0.55), 1.0);
}`;

// ---- 16t glass spheres ----------------------------------------------------------------------------------------

const SPHERES_FRAG = AUDIO_HEAD + `UNI float size;    // range 0.15 0.6
UNI float pulse;   // range 0 1
UNI float speed;   // range 0 2
UNI float shine;   // range 0.3 2.5
UNI vec3 colA;     // color
UNI vec3 colB;     // color
UNI vec3 colC;     // color
UNI vec3 colD;     // color
` + LOOK_GLSL + `
// THE IDEA
// The frame is cut into a hexagonal grid (every second row shifted by half). The nearest grid point is a sphere's
// centre. Inside a sphere, x and y across it give the third coordinate z = sqrt(1 - x*x - y*y): the round surface's
// normal. Polished balls show mostly reflections: we mirror the view on that normal (reflect) and look up what the
// mirror sees in a made-up studio, env(): a big soft window light, a dark room, the neighbouring balls at the horizon.
// That reflection, tinted with the ball's colour (metal and coloured glass tint what they reflect), is the whole look.

const float SQ3 = 1.7320508;

// the ball colour of a grid cell: one of the four colours, by a hash of the cell
vec3 ballColor(vec2 id)
{
    float h = hash(id + 3.7);
    return h < 0.3 ? colA : h < 0.55 ? colB : h < 0.8 ? colC : colD;
}

// the nearest hexagonal grid point to g (in grid units: neighbours 1 apart): (centre, cell id)
vec4 hexCell(vec2 g)
{
    vec2 r = vec2(1.0, SQ3);
    vec2 a = mod(g, r) - r * 0.5, b = mod(g - r * 0.5, r) - r * 0.5;   // two shifted square grids make the hex grid
    vec2 o = dot(a, a) < dot(b, b) ? a : b;
    vec2 c = g - o;
    return vec4(c, floor(c * vec2(2.0, 2.0 / SQ3) + 0.5));
}

// the main light's direction: upper left and towards the viewer, turned round the view axis by ang
vec3 keyDir(float ang) { return normalize(vec3(-0.62 * cos(ang) - 0.55 * sin(ang), -0.62 * sin(ang) + 0.55 * cos(ang), 0.75)); }

// the studio, seen in direction R (z towards the viewer): a soft gradient from the light side to the dark side, a big
// softbox (the window), a small hard light opposite (the rim line), the neighbouring balls at the horizon
vec3 env(vec3 R, float ang, vec2 centre)
{
    vec3 L = keyDir(ang);
    float g = dot(R, L);
    // the room: a broad soft gradient, warm white towards the light, almost black away from it
    vec3 col = vec3(0.012) + vec3(0.30, 0.28, 0.26) * pow(smoothstep(-0.4, 1.0, g), 2.0);
    // the softbox: a tall soft oval of light around L (in a frame made of L and two directions across it)
    vec3 ax = normalize(cross(L, vec3(0.0, 0.0, 1.0)));
    vec3 ay = cross(ax, L);
    vec2 w = vec2(dot(R, ax), dot(R, ay));
    float win = smoothstep(1.0, 0.3, length(w / vec2(0.42, 0.66))) * step(0.0, g);
    col += vec3(1.0, 0.96, 0.9) * win * 1.25;
    // a small hard light behind and opposite: a thin bright line on the far rim
    float kick = pow(max(dot(R, normalize(vec3(-L.xy * 1.2, -0.25))), 0.0), 24.0);
    col += vec3(1.0, 0.92, 0.85) * kick * 1.3;
    // at the horizon (R almost in the frame's plane) the mirror sees the six neighbouring balls: their colours, dim,
    // each by how well R points at it (smooth weights: no seams)
    float side = pow(1.0 - abs(R.z), 2.5);
    vec2 dir = normalize(R.xy + 1e-4);
    for (int k = 0; k < 6; k++)
    {
        float a = float(k) * 1.0472;
        vec2 nd = vec2(cos(a), sin(a));
        vec4 nb = hexCell(centre + nd);
        col += ballColor(nb.zw) * side * 0.4 * pow(max(dot(dir, nd), 0.0), 6.0);
    }
    return col;
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);
    // the grid drifts slowly sideways; size is the distance between neighbours in frame heights
    vec2 g = p / size + vec2(time * speed * 0.04, time * speed * 0.013);
    vec4 cell = hexCell(g);
    vec2 o = g - cell.xy;                                           // position in the cell, 1 = neighbour distance
    // each ball breathes with the bass, by the spectrum band of its column: low bands left, high bands right
    float band = spectrum(clamp(tc.x + (hash(cell.zw) - 0.5) * 0.15, 0.0, 1.0));
    float rad = 0.44 + pulse * (0.055 * bass + 0.04 * band) + 0.006 * sin(time * 0.9 + hash(cell.zw) * 6.3);
    rad = min(rad, 0.5);
    float d = length(o) / rad;                                      // 0 at the centre, 1 at the rim
    // the light: drifts slowly by itself, every ball's a little differently; the beat swings it
    float ang = time * speed * 0.12 + 0.35 * beat + (hash(cell.zw + 9.0) - 0.5) * 0.5;
    vec3 base = ballColor(cell.zw);
    // warmer and brighter with the level: towards orange
    base = mix(base, base * vec3(1.25, 0.95, 0.75) + vec3(0.06, 0.02, 0.0), 0.5 * min(lv, 1.0)) * (0.85 + 0.35 * lv);

    // between the balls: black, a faint warm glow from them (the gaps are not dead)
    float gap = length(o) - rad;
    vec3 col = vec3(0.012, 0.008, 0.007) + base * 0.06 * exp(-max(gap, 0.0) * 18.0);
    float aa = fwidth(d) * 1.5;
    float inside = smoothstep(1.0, 1.0 - aa, d);
    if (inside > 0.0)
    {
        vec2 xy = o / rad;
        vec3 N = vec3(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
        vec3 R = reflect(vec3(0.0, 0.0, -1.0), N);
        vec3 refl = env(R, ang, cell.xy);
        vec3 L = keyDir(ang);
        // the body: the ball's own colour, lit softly from the light side (wrapped: the shadow side is not black)
        float wrap = pow(clamp(dot(N, L) * 0.5 + 0.5, 0.0, 1.0), 2.2);
        vec3 body = base * (0.05 + 0.75 * wrap);
        // glass: light enters on the lit side and comes out glowing on the far side (the ball works as a lens)
        float lens = pow(clamp(dot(N.xy, -normalize(L.xy)), 0.0, 1.0), 1.5) * N.z;
        body += base * base * lens * 0.55;
        // fresnel: the rims mirror more and whiter, the face mirrors tinted by the ball's colour (polished, coloured)
        float fres = 0.06 + 0.94 * pow(1.0 - N.z, 4.0);
        vec3 ball = body + refl * mix(base * 1.1 + 0.15, vec3(1.0), fres) * shine * (0.55 + 0.6 * fres);
        // the ball sits in its neighbours' shadow at its very rim: darker just inside the bright rim line
        ball *= 0.7 + 0.3 * smoothstep(1.0, 0.9, d);
        // the thin bright rim: the very edge mirrors the whole lit studio at a grazing angle
        ball += vec3(1.0, 0.9, 0.8) * pow(1.0 - N.z, 7.0) * 0.45 * shine * (0.6 + 0.4 * wrap);
        col = mix(col, ball, inside);
    }
    col = col / (1.0 + 0.2 * max(col - 0.9, 0.0));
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
    intro: `After a Blender loop of glass cables: translucent tubes swirl and cross through a deep navy room in long waves; some carry electric-blue light inside.
      Each tube is round glass: it bends the background a little, has dark rims and a sharp white highlight along its top. Far ones are thinner, darker and softer.
      Beats send bright pulses running along the lit tubes, the level brightens their light, the bass sways the waves. In silence they drift slowly.`,
    frag: CABLES_FRAG,
    values: { cables: 14, thick: 1.2, sway: 1.0, speed: 0.5, glow: 1.2, ...vec3("light", [0.15, 0.45, 1.0]), ...vec3("glass", [0.45, 0.6, 0.95]), ...vec3("bg", [0.012, 0.02, 0.07]) },
    notes: {
      audio: "beat: pulses of light flare along the lit cables. level: their inner light brightens. bass: the waves swing wider and move on.",
      shader: `Open Fragment Code: wave() is a cable's centre line (two sines) and its slope; main() loops over the cables from far to near.
        For each: d = distance across the cable, s = d / radius = where on the round cross-section; from s the normal N,
        then refraction (backdrop() sampled off by N), the light inside (strongest at s = 0), dark rims (fresnel) and the highlight (spec).
        cables (how many), thick, sway (wave height), speed, glow and the colours light, glass, bg are SEL controls.`,
    },
    still: 60,
  },
  {
    name: "16t-glass-spheres",
    title: "16t · Glass spheres",
    intro: `After a Blender render of polished balls: big glossy spheres in copper, rose, orange and red-brown, packed in a hexagonal grid and cut off by the frame.
      Each one mirrors a soft studio window on one side, dark on the other, with a bright thin rim and the colours of its neighbours at its edge.
      The bass makes them swell, each by the spectrum band of its column; a beat swings the reflected light; the level warms the colours. In silence the light drifts slowly.`,
    frag: SPHERES_FRAG,
    values: { size: 0.36, pulse: 0.6, speed: 0.5, shine: 1.0, ...vec3("colA", [0.85, 0.45, 0.25]), ...vec3("colB", [0.95, 0.5, 0.55]), ...vec3("colC", [1.0, 0.5, 0.15]), ...vec3("colD", [0.45, 0.12, 0.08]) },
    notes: {
      audio: "bass: the balls swell, each by the spectrum band of its column (low left, high right). beat: the reflected window swings. level: warmer, brighter colours.",
      shader: `Open Fragment Code: hexCell() finds the nearest ball centre (two shifted square grids); main() turns the position on the ball into a normal N,
        mirrors the view on it (reflect) and asks env() what the mirror sees: a soft window, a small hard light (the rim line), the neighbours' colours at the horizon.
        The ball's colour tints the reflection; fresnel makes the rims whiter. size (ball distance in frame heights), pulse, speed, shine and four colours are SEL controls.`,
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
