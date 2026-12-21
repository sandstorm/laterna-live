// 16w Photo logo: many photos as tiles swarm through the dark, fly past the camera and, every half minute or so,
// come together into the logo or a word: a photo mosaic in the shape of the mark. One CustomShader_v2.
import { AUDIO_HEAD, LOOK_GLSL, MARK_GLSL, MARK_HEAD, NEOS, vec3, type Look } from "./look.ts";

const FRAG = AUDIO_HEAD + MARK_HEAD + `UNI sampler2D photos; // the photo atlas: 4 x 4 photos (see the notes)
UNI float speed;   // range 0 3
UNI float tiles;   // range 8 40
UNI float size;    // range 0.3 0.98
UNI float chaos;   // range 0 1
UNI float rest;    // range 0 1
UNI vec3 glow;     // color
UNI vec3 bg;       // color
` + LOOK_GLSL + MARK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The idea. The plane is a grid of square tiles ("tiles" rows per frame height), each tile one photo.
// A tile whose home (its grid cell) lies on the mark is a MARK tile; all others are SWARM tiles.
// 3D, faked in 2D: every tile belongs to one of GROUPS groups, and all tiles of a group sit at one depth d
// (the camera's distance; 1 = the plane where the mark is assembled). In perspective a point at depth d shows up at
// (its position) / d, so the other way round a pixel p sees the point p * d on that group's plane. Per group we look up
// the one grid cell there, check that its tile belongs to the group, and draw it if the pixel is inside it.
// No loop over all tiles: GROUPS x 2 cell look-ups per pixel, whatever the number of tiles.
// Mark tiles and swarm tiles of a group fly together while scattered; to assemble, the mark tiles' depth goes to 1
// and their sideways drift to 0 (they land on their home cells: the mosaic), while the swarm keeps flying, dimmed.
// Of all hits the two nearest are kept and painted (tiles are opaque: two are enough where tiles overlap).
// ---------------------------------------------------------------------------------------------------------------

#define GROUPS 6
#define LAYERS 12 // two per group: its mark tiles and its swarm tiles

// a photo of the atlas: idx 0..15 (left to right, top to bottom), uv 0..1 inside it (y up), lod: the mipmap level.
// The atlas is uploaded flipped (the image's top row lands at v = 1), so row 0 is the top quarter of v.
vec3 photo(float idx, vec2 uv, float lod)
{
    vec2 cell = vec2(mod(idx, 4.0), 3.0 - floor(idx / 4.0));
    uv = clamp(uv, 0.01, 0.99);                                                 // never bleed into the neighbour photo
    return textureLod(photos, (cell + uv) / 4.0, lod).rgb;
}

// rotate v by angle a
vec2 rot(vec2 v, float a) { float c = cos(a), s = sin(a); return vec2(c * v.x - s * v.y, s * v.x + c * v.y); }

// how much the tile whose home cell is c lies on the mark (0 off, 1 on): the mark's cover of the cell's area,
// read from a mipmap level (blurred); a tile counts as on the mark from 0.3 on, so thin strokes keep a row of tiles
float onMark(vec2 c)
{
    vec2 home = (c + 0.5) / tiles;                                              // the cell's centre, frame heights, centred
    vec2 uv = markUV(home / vec2(aspect, 1.0) + 0.5, vec2(0.5, 0.5), size);
    float texels = markTexels() / (tiles * size * aspect);                      // mark pixels per tile
    return markCover(uv, texels * 0.5);                                        // half a tile: thin strokes still count
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);
    float px = fwidth(p.y);                                                     // one pixel in frame heights
    float wild = chaos + lv;                                                    // how wild the flight is: silence = chaos

    // The cycle (24 s at speed 1): gather (6 s) -> mark held (~8 s) -> burst (2 s) -> swarm (~8 s). asm 0..1.
    float ph = fract(time * speed / 24.0 + 0.27);
    float asm_ = smoothstep(0.0, 0.25, ph) * (1.0 - smoothstep(0.62, 0.7, ph));

    // the background: dark, a soft halo in the glow colour behind where the mark is assembled
    vec2 muv = markUV(tc, vec2(0.5, 0.5), size);
    vec2 inBox = smoothstep(0.0, 0.12, min(muv, 1.0 - muv));                    // fades to 0 at the mark's box: no hard edge
    float halo = markCover(muv, markTexels() * 0.03) * inBox.x * inBox.y;
    vec3 col = bg * (1.2 - 0.7 * length(p)) + glow * (0.05 + 0.03 * lv) * exp(-length(p) * 2.5);
    col += glow * halo * 0.25 * asm_;

    // The two nearest tile hits (colour, coverage, depth): tiles are opaque, so two are enough for the edges where
    // one tile overlaps another. Shadows of all layers darken what lies behind.
    vec3 c1 = vec3(0.0), c2 = vec3(0.0);
    float a1 = 0.0, a2 = 0.0, d1 = 10.0, d2 = 10.0, shadow = 0.0;
    for (int i = 0; i < LAYERS; i++)
    {
        int k = i / 2;                                                          // the group
        bool markSet = (i - k * 2) == 0;                                        // even layers: mark tiles, odd: swarm tiles
        float rk = hash1(float(k) + 1.0);

        // The group's flight: from far (2.3) towards the camera and past it (0.22), again and again, its own pace.
        float u = fract(rk * 3.7 + time * speed * (0.018 + 0.025 * rk) * (0.7 + 0.5 * wild));
        float d = mix(2.3, 0.15, u);
        vec2 side = (vec2(hash1(rk * 13.0), hash1(rk * 29.0)) - 0.5) * (0.4 + 0.4 * wild);
        side += 0.06 * vec2(sin(time * 0.31 + rk * 9.0), cos(time * 0.23 + rk * 5.0));
        // The mark tiles' groups land one after the other (rk), and loud beats knock them out of place for a moment.
        float a = markSet ? clamp(asm_ * 1.6 - rk * 0.6, 0.0, 1.0) : 0.0;
        a = a * a * (3.0 - 2.0 * a);
        a *= 1.0 - beat * lv * (0.1 + 0.25 * rk);
        d = mix(d, 1.0 + 0.003 * (rk - 0.5), a);
        side *= 1.0 - a;
        // every beat pulls each group a little towards the camera, by its own amount: the swarm jumps
        d -= beat * (0.02 + 0.06 * rk) * (0.5 + lv);
        if (d < 0.08) continue;

        // which cell of this group's plane the pixel sees, and is that tile one of this layer's?
        vec2 g = (p * d + side) * tiles;
        vec2 c = floor(g);
        if (floor(hash(c * 0.731 + 0.5) * float(GROUPS)) != float(k)) continue;
        float m = onMark(c);
        if (markSet != (m > 0.3)) continue;
        if (!markSet && hash(c + 61.0) > 0.5) continue;                         // only every other swarm tile: air between them

        // The tile inside its cell: loc = the pixel's position from the cell's centre, in cell units.
        vec2 loc = g - c - 0.5;
        float h1 = hash(c + 17.0), h2 = hash(c + 41.0), h3 = hash(c + 73.0);
        float free_ = 1.0 - a;                                                  // 0 landed, 1 flying
        // flying: smaller, pushed off the centre, turned in the plane, slowly spinning
        float half_ = mix(0.5 - 0.05, 0.27 + 0.05 * h1, free_);
        loc -= (vec2(h1, h2) - 0.5) * 0.2 * free_;
        float turn = free_ * ((h2 - 0.5) * 1.6 + time * (h3 - 0.5) * (0.6 + 1.2 * wild));
        loc = rot(loc, -turn);
        // tilted about its own vertical axis (3D: it gets narrow, the near edge a little taller); a beat flips some
        // tiles once round (a full turn in half a second, the back side shows for a moment)
        float flipSel = step(hash(c + floor(time * 0.5) * 7.13), 0.12 + 0.35 * clamp(lv, 0.0, 1.0));
        float b = 1.0 - beat;
        float tilt = free_ * sin(time * (0.4 + h3) + h1 * 6.2832) * (0.5 + 0.5 * wild);
        tilt += flipSel * 6.2832 * b * b * (3.0 - 2.0 * b) * step(0.001, beat);
        float ct = cos(tilt);
        float back = step(ct, 0.0);
        loc.x /= sign(ct) * max(abs(ct), 0.02);
        loc.y /= 1.0 + 0.35 * sin(tilt) * loc.x;
        // swarm tiles while the mark stands: smaller (so the mark reads clearly)
        if (!markSet) half_ *= mix(1.0, 0.75, asm_);
        // the fly-past: a tile fades in far away and out just before it reaches the camera
        float fade = mix(smoothstep(0.0, 0.1, u) * smoothstep(1.0, 0.92, u), 1.0, a);

        // the edge: distance to it on screen (anti-aliased; near tiles out of focus: softer)
        vec2 edge = half_ - abs(loc);
        float inside = min(edge.x * max(abs(ct), 0.05), edge.y) / tiles / d;
        float soft = px * (1.0 + 6.0 * smoothstep(0.6, 0.25, d));
        float cover = smoothstep(-soft, soft, inside) * fade;
        // a soft shadow round the tile, a little below it (frame heights)
        vec2 se = half_ + 0.12 - abs(loc + vec2(0.0, 0.08));
        float sh = smoothstep(0.0, 0.2, min(se.x, se.y)) * 0.45 * fade;
        if (!markSet) sh *= 1.0 - asm_;
        shadow = max(shadow, sh);
        if (cover <= 0.0) continue;

        // the photo: one of the 16, a crop of it (zoom and offset per tile), so neighbours rarely look alike
        float idx = floor(hash(c + 3.3) * 16.0);
        float z = 0.45 + 0.4 * h3;
        vec2 off = vec2(hash(c + 9.1), hash(c + 5.7)) * (1.0 - z);
        vec2 uv = loc / (2.0 * half_) + 0.5;
        uv.x = mix(uv.x, 1.0 - uv.x, back);
        float onScreen = 2.0 * half_ / tiles / d / px;                          // the tile's width in pixels
        float lod = log2(max(z * 512.0 / max(onScreen * abs(ct), 1.0), 1.0));
        vec3 pc = photo(idx, off + uv * z, lod);
        // the back side: the photo dark through a coloured card
        pc = mix(pc, glow * 0.25 + pc * 0.15, back);
        // light: brighter facing the camera, a sheen across, a thin bright rim
        pc *= 0.75 + 0.3 * abs(ct) + 0.1 * loc.y / half_;
        pc += glow * exp(-max(inside, 0.0) / (px * 1.5)) * (0.15 + 0.5 * beat * flipSel);
        // depth of field, faked: far tiles sink into the dark and lose colour; swarm tiles dim while the mark stands
        float far_ = max(d - 1.0, 0.0);
        pc = mix(pc, vec3(dot(pc, vec3(0.3, 0.5, 0.2))), clamp(far_ * 0.6, 0.0, 0.6)) * exp(-far_ * 1.1);
        if (!markSet)
        {
            pc *= mix(1.0, rest, asm_);
            cover *= mix(1.0, smoothstep(0.9, 1.3, d), asm_);                  // no swarm tile in front of the mark
        }
        else pc *= 1.0 + 0.15 * a;
        // keep it if it is one of the two nearest so far
        if (d < d1) { c2 = c1; a2 = a1; d2 = d1; c1 = pc; a1 = cover; d1 = d; }
        else if (d < d2) { c2 = pc; a2 = cover; d2 = d; }
    }

    // paint: the shadows, the second nearest tile, the nearest on top
    col *= 1.0 - shadow * (1.0 - a1) * (1.0 - a2);
    col = mix(col, c2, a2);
    col = mix(col, c1, a1);
    outColor = vec4(finish(col, p, 0.55), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16w-photo-logo",
  title: "16w · Photo logo",
  intro: `After a Blender loop of photo tiles that swarm through the dark and gather into a logo.
    Many photos as small square tiles fly towards you and past you, turning and tilting; every 24 seconds or so they land and form the mark (a word or the logo) as a photo mosaic, hold it, then burst apart again.
    While the mark stands, the other tiles keep flying behind it, dimmed.
    In silence it still swarms and gathers; the louder, the wilder the flight; every beat makes tiles flip round and jump.`,
  frag: FRAG,
  values: { speed: 1, tiles: 22, size: 0.78, chaos: 0.3, rest: 0.18, ...vec3("glow", NEOS.cyan), ...vec3("bg", [0.012, 0.012, 0.03]), useText: true },
  mark: { logo: "neoscon", text: "NEOS" },
  images: { photos: "photos-placeholder.jpg" },
  notes: {
    audio: `The level makes the flight wilder (faster, further apart, more spin), on top of chaos; loud beats knock the assembled tiles out of place for a moment.
      Every beat pulls the swarm towards the camera and flips some tiles once round (more of them when loud), their rims flash.`,
    shader: `The photos: one image, an atlas of 4 x 4 photos of the same size (square works best), numbered 1-16 left to right, top to bottom; photos-placeholder.jpg is 2048 x 2048 (cells of 512).
      Swap it in SEL (photos) for real ones. Build one from 16 photos, e.g. with ImageMagick: magick montage photo*.jpg -resize 512x512^ -gravity center -extent 512x512 -tile 4x4 -geometry +0+0 atlas.jpg
      (or ffmpeg: ffmpeg -i photo%02d.jpg -vf "scale=512:512:force_original_aspect_ratio=increase,crop=512:512,tile=4x4" -frames:v 1 atlas.jpg). photo() reads one photo of it.
      main() is the 3D: six groups of tiles, each at its own depth d; a pixel p sees p * d on a group's plane, finds the grid cell there and checks that its tile is the group's.
      Each group is looked up twice: for its mark tiles (onMark(): the mark covers the tile's home cell) and its swarm tiles. To assemble, the mark tiles' depth goes to 1 and their drift to 0: they land on their homes.
      Inside its cell a tile is shrunk, shifted, turned and tilted (the 3D look) and shows a crop of one photo. The two nearest hits are painted over soft shadows.
      Controls: speed (the cycle, 24 s at 1, and the flight), tiles (rows of the grid: more = finer mosaic), size (the mark), chaos (how wild it flies in silence), rest (how bright the swarm stays while the mark stands),
      glow (rims, halo, the tiles' back sides), bg; useText: the word (on) or the logo (the NeosCon logo: its "N" becomes a mosaic, its thin lettering is thinner than a tile and only leaves a few stray tiles; a bold short word reads best). Cost: twelve cell look-ups per pixel (a few hashes and a mipmap read each), one photo read per tile hit (usually one or two).`,
  },
  still: 60,
}];
