// 16w Tile shatter: a picture (an eye with the logo or text on it) cut into tiles of mixed sizes that break away,
// fly towards the camera and past it, float scattered in the dark and come back together. One CustomShader_v2.
import { AUDIO_HEAD, LOOK_GLSL, MARK_GLSL, MARK_HEAD, NEOS, vec3, type Look } from "./look.ts";

const FRAG = AUDIO_HEAD + MARK_HEAD + `UNI float speed;   // range 0 3
UNI float tiles;   // range 4 24
UNI float shatter; // range 0 1
UNI float size;    // range 0.2 0.9
UNI vec3 colA;     // color
UNI vec3 rim;      // color
UNI vec3 bg;       // color
` + LOOK_GLSL + MARK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The idea. A picture is cut into tiles. Every tile belongs to one of GROUPS groups (picked by its random number),
// and all tiles of a group sit at the same depth d (the camera's distance, 1 = where the picture is whole).
// Perspective in 2D: a point at depth d shows up at (its position) / d on the screen. So, the other way round,
// a pixel p shows what lies at p * d on that group's plane. For each group we look up the tile at p * d, check
// that this tile belongs to the group and that the pixel is inside it (tiles shrink and vanish while they fly),
// and keep the hits. Groups at different depths overlap; we paint them far to near.
// While the picture is whole all groups have d ~ 1 (a little off each other: the tiles sit at slightly different
// depths), so every pixel finds exactly one tile: the picture. Pulled apart, each group has its own d: a group
// flying towards the camera (d getting small) grows and spreads out from the centre, a far one shrinks into it.
// ---------------------------------------------------------------------------------------------------------------

#define GROUPS 8

// The picture: an eye close up, orange-gold fibres round a black pupil, white of the eye, warm skin, eyelids.
// q: frame position, centred, y up, frame heights. lv: the level (the pupil narrows when it is loud).
vec3 eye(vec2 q, float lv)
{
    float r = length(q);
    float a = atan(q.y, q.x);
    // the almond of the eye: the lids are two arcs; lid > 0 inside the eye
    float lidY = 0.47 * (1.0 - pow(abs(q.x) / 0.95, 2.0));
    float lid = lidY - abs(q.y - 0.02 * q.x);
    // skin: warm, a little texture, darker into the corners of the frame
    vec3 skin = vec3(0.62, 0.45, 0.38) * (0.75 + 0.5 * fbm(q * 9.0)) * (1.0 - 0.4 * length(q));
    skin *= 1.0 - 0.5 * smoothstep(0.08, 0.0, -lid);                            // the shadow of the lid's crease
    // the white of the eye: not white, a pinkish grey, red veins and shadow towards the corners and under the lid
    float vein = smoothstep(0.62, 0.8, vnoise(vec2(a * 9.0, r * 3.0)) * vnoise(q * 25.0 + 3.0) * 1.6);
    vec3 white = mix(vec3(0.82, 0.78, 0.74), vec3(0.7, 0.25, 0.22), vein * smoothstep(0.35, 0.8, r));
    white *= 1.0 - 0.55 * smoothstep(0.35, 0.95, abs(q.x)) - 0.4 * smoothstep(0.25, 0.47, q.y);
    // the iris: thin radial fibres (noise stretched along the angle), gold at the pupil, brown-orange outside
    float R = 0.36;
    float pr = 0.11 * (1.0 - 0.4 * clamp(lv, 0.0, 1.0)) * (1.0 + 0.04 * sin(time * 0.8));
    float k = clamp((r - pr) / (R - pr), 0.0, 1.0);
    float fib = vnoise(vec2(a * 70.0, r * 9.0)) * 0.6 + vnoise(vec2(a * 190.0 + 5.0, r * 4.0)) * 0.6;
    vec3 iris = mix(colA * 1.3, colA * vec3(0.75, 0.42, 0.25), smoothstep(0.15, 0.8, k)) * (0.35 + fib);
    iris *= 1.0 - 0.75 * smoothstep(0.75, 1.0, k);                               // the dark ring at the edge of the iris
    iris += colA * 0.5 * exp(-pow((r - pr) / 0.015, 2.0));                       // a bright rim round the pupil
    iris = mix(vec3(0.01), iris, smoothstep(pr - 0.004, pr + 0.006, r));        // the pupil
    iris += vec3(0.9) * smoothstep(0.035, 0.0, length(q - vec2(-0.09, 0.1)));    // a window's reflection
    vec3 inside = mix(iris, white, smoothstep(R - 0.006, R + 0.006, r));
    inside *= 1.0 - 0.45 * smoothstep(0.1, 0.0, lid);                            // the lid shades the eye
    return mix(skin, inside, smoothstep(-0.005, 0.005, lid));
}

// The whole picture: the eye with the mark (logo or text) laid over it, cream with a soft dark shadow.
// q: frame position, centred. Works everywhere, also outside the frame (tiles that flew in from outside).
vec3 picture(vec2 q, float lv)
{
    vec3 col = eye(q, lv);
    vec2 tc = q / vec2(aspect, 1.0) + 0.5;
    vec2 uv = markUV(tc, vec2(0.5, 0.5), size);
    float shadow = markCover(uv + vec2(-0.004, 0.02), markTexels() * 0.02);
    col *= 1.0 - 0.75 * clamp(shadow * 1.6, 0.0, 1.0);
    return mix(col, vec3(1.0, 0.95, 0.86), markAlpha(uv));
}

// The tile at grid position g (grid units): xy = its centre, zw = its half size. The grid is subdivided by chance:
// some 2 x 2 cells are one big tile, some cells stay whole, the rest are cut into quarters or into flat strips.
vec4 tileAt(vec2 g)
{
    vec2 c2 = floor(g / 2.0);
    if (hash(c2 + 3.1) < 0.16) return vec4((c2 + 0.5) * 2.0, 1.0, 1.0);        // a big tile
    vec2 c = floor(g);
    float h = hash(c);
    if (h < 0.3) return vec4(c + 0.5, 0.5, 0.5);                                // a whole cell
    if (h < 0.55) return vec4(c.x + 0.5, floor(g.y * 4.0) / 4.0 + 0.125, 0.5, 0.125); // four wide flat strips
    vec2 c1 = floor(g * 2.0) / 2.0;
    if (hash(c1 + 7.0) < 0.5) return vec4(c1 + 0.25, 0.25, 0.25);               // a quarter
    return vec4(c1.x + 0.25, floor(g.y * 4.0) / 4.0 + 0.125, 0.25, 0.125);     // a quarter cut in two flat strips
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);
    float px = fwidth(p.y);                                                     // one pixel in frame heights

    // The cycle (about 32 s at speed 1): whole -> breaking apart -> scattered -> coming back. cyc 0..1.
    float ph = fract(time * speed / 32.0 + 0.08);
    float cyc = smoothstep(0.15, 0.4, ph) * (1.0 - smoothstep(0.75, 0.97, ph));
    // How far it breaks: in silence only "shatter" (a little loosening), the louder the further.
    float e = clamp(cyc * (shatter + lv), 0.0, 1.0);
    float ee = e * e * (3.0 - 2.0 * e);

    // the hits of each group: colour, coverage, depth
    vec3 hc[GROUPS];
    float ha[GROUPS];
    float hd[GROUPS];
    for (int k = 0; k < GROUPS; k++)
    {
        float rk = hash1(float(k) + 1.0);
        // depth while whole: 1, each group a little off and breathing (the tiles' slightly different depths)
        float dWhole = 1.0 + 0.004 * (rk - 0.5) + 0.004 * sin(time * 0.7 + rk * 6.2832);
        // depth while scattered: flying towards the camera from far (1.9) to past it (0.2), then again from far
        float u = fract(rk * 3.7 + time * speed * (0.02 + 0.03 * rk));
        float dFly = mix(1.9, 0.2, u);
        float d = mix(dWhole, dFly, ee);
        // a beat knocks the groups towards the camera, each by its own amount: the picture cracks for a moment
        d -= beat * (0.04 + 0.1 * rk) * (0.4 + lv) * (1.0 - 0.5 * ee);
        // groups also drift sideways once loose, further when it is loud
        vec2 side = (vec2(hash1(rk * 13.0), hash1(rk * 29.0)) - 0.5) * 0.5 * ee * (1.0 + lv);
        side += 0.03 * ee * vec2(sin(time * 0.3 + rk * 9.0), cos(time * 0.23 + rk * 5.0));
        // which plane point this pixel sees in this group, in grid units (tiles rows per frame height)
        vec2 q = p * d + side;
        vec2 g = q * tiles;
        vec4 t = tileAt(g);
        float id = hash(t.xy * 0.731 + 0.5);
        hc[k] = vec3(0.0); ha[k] = 0.0; hd[k] = d;
        if (floor(id * float(GROUPS)) != float(k) || d < 0.05) continue;       // not one of this group's tiles
        // the tile shrinks when loose (gaps open), vanishes one by one, and fades out just before it passes the camera
        float hid = hash(t.xy + 17.0);
        float shrink = mix(1.0, 0.6 + 0.3 * hid, ee) * clamp((hash(t.xy + 41.0) + 0.08 - ee * 0.48) / 0.08, 0.0, 1.0);
        shrink *= mix(1.0, smoothstep(0.0, 0.08, u) * smoothstep(1.0, 0.85, u), smoothstep(0.0, 0.4, ee));
        vec2 loc = g - t.xy;
        float gap = 0.004 * tiles / d;                                          // the thin black gaps, in grid units
        vec2 half_ = t.zw * shrink - gap;
        vec2 edge = half_ - abs(loc);
        float inside = min(edge.x, edge.y) / tiles / d;                         // distance to the tile's edge on screen
        float cover = smoothstep(-px, px, inside) * step(0.0, min(half_.x, half_.y));
        if (cover <= 0.0) continue;
        // the tile shows its own piece of the picture (squeezed when it shrank)
        vec2 src = (t.xy + loc / max(shrink, 0.01)) / tiles;
        vec3 c = picture(src, lv);
        c *= 0.85 + 0.3 * hid;                                                  // each tile catches the light a little differently
        c += 0.08 * (loc.y / max(t.w, 0.01)) * vec3(1.0);                       // a soft sheen across the tile
        // glowing rims: faint while whole, brighter when loose and on a beat
        float rimLine = exp(-max(inside, 0.0) / (px * 2.5));
        c += rim * rimLine * (0.05 + 0.2 * ee + 0.6 * beat * ee);
        // far tiles sink into the dark, and a few loose ones glow in the rim colour (the cyan tiles of the reference)
        c *= exp(-max(d - 1.0, 0.0) * 0.6);
        c = mix(c, rim * (0.6 + 0.9 * hid) * (0.6 + lv), step(0.94, hash(t.xy + 5.0)) * ee * 0.85);
        hc[k] = c; ha[k] = cover;
    }

    // paint far to near: pick the farthest group not painted yet, eight times (8 x 8 compares: cheap)
    vec3 col = bg * (1.0 - 0.6 * length(p)) + rim * 0.04 * ee * exp(-length(p) * 2.0);
    float done[GROUPS];
    for (int k = 0; k < GROUPS; k++) done[k] = 0.0;
    for (int n = 0; n < GROUPS; n++)
    {
        int best = 0;
        float far_ = -1.0;
        for (int k = 0; k < GROUPS; k++) if (done[k] < 0.5 && hd[k] > far_) { far_ = hd[k]; best = k; }
        done[best] = 1.0;
        col = mix(col, hc[best], ha[best]);
    }
    outColor = vec4(finish(col, p, 0.55), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16w-tile-shatter",
  title: "16w · Tile shatter",
  intro: `After a Blender loop of a picture cut into tiles that break away and fly past the camera.
    An eye close up, the logo (or a text) over it, cut into tiles of mixed sizes: big ones, small ones, flat strips.
    About every 30 seconds the tiles loosen, fly towards you and past you, float scattered in the dark and come back together.
    In silence it only loosens a little and the tiles breathe; the louder, the further it breaks; every beat cracks it.`,
  frag: FRAG,
  values: { speed: 1, tiles: 9, shatter: 0.35, size: 0.6, ...vec3("colA", [0.95, 0.62, 0.2]), ...vec3("rim", NEOS.cyan), ...vec3("bg", [0.01, 0.012, 0.02]), useText: false },
  mark: { logo: "neoscon", text: "NEOS" },
  notes: {
    audio: `The level decides how far the picture breaks (shatter is the part that stays in silence) and how far the loose tiles drift apart.
      Each beat knocks the tiles towards the camera, each group by its own amount: the picture cracks for a moment, and the rims of loose tiles flash.`,
    shader: `picture() is the source image: eye() draws an eye from noise (fibres of the iris, white, lids, skin), the mark goes on top with a soft shadow.
      tileAt() cuts the plane into tiles of mixed sizes. main() is the 3D: eight groups of tiles, each at its own depth d; a pixel p sees p * d on a group's plane.
      For each group: which tile is there, does it belong to the group, is the pixel inside it (shrinking, vanishing), and what piece of the picture does it show.
      Then the groups are painted far to near. Controls: speed (the cycle, ~32 s at 1, and the flight), tiles (rows of the grid), shatter (how far it breaks in silence),
      size (the mark), colA (the iris), rim (glowing edges and the few glowing tiles), bg. Cost: eight tile look-ups per pixel and the picture once per tile hit (usually one or two).`,
  },
  still: 60,
}];
