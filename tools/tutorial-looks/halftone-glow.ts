// 16o Halftone glow: one huge glyph (or the logo) as a dense grid of round dots, each as big as a blurred copy of the
// glyph is bright under it, coloured by how deep inside the stroke it sits (white core, mint edge, faint violet
// outside), with a glow. After a Blender loop of a halftone "a". Unlike 16e (two prints, misregistered): one print,
// a gradient map, light.
import { AUDIO_HEAD, LOOK_GLSL, MARK_GLSL, MARK_HEAD, vec3, type Look } from "./look.ts";

const FRAG = AUDIO_HEAD + MARK_HEAD + `UNI float rows; // range 30 140
UNI float size; // range 0.3 1.2
UNI float blur; // range 0.5 4
UNI float glow; // range 0 2
UNI vec3 core; // color
UNI vec3 edge; // color
UNI vec3 bg; // color
` + LOOK_GLSL + MARK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The idea:
//  - Cut the frame into square cells, "rows" of them from top to bottom. Each cell draws one round dot.
//  - The dot asks the mark how bright it is around the cell's centre, blurred (a mipmap level a few cells wide).
//    Bright = a big dot, dark = a tiny one. The blur makes the dots shrink gradually towards the stroke's edges.
//  - The same blurred value picks the colour (a gradient map): deep inside the stroke the core colour (white, a hint
//    of lilac), near its edges the edge colour (mint), outside a faint violet. That is what makes it look lit.
//  - Glow: every dot gets a soft halo, and the whole mark a wide one (an even coarser mipmap level).
// The mark is read only per cell (all pixels of a cell ask the same place), so it costs four texture reads a pixel.
// ---------------------------------------------------------------------------------------------------------------

// how wide the mark is (a part of the frame's width). The text (one letter) fills the frame's height: its texture
// is a whole line (room above and below a small letter), so it is made about twice the frame's height.
// The logo is wide: it fits the width.
float markSize()
{
    return useText ? size * 2.1 * markAspect() / aspect : min(size, 0.95 * markAspect() / aspect);
}
// where the mark's centre sits (pos.y smaller = lower). The text texture is a whole line, the letter sits high in
// it: move the text down by a part of its height so the letter is in the middle (found by looking)
vec2 markPos()
{
    return vec2(0.5, useText ? 0.5 - 0.09 * markSize() * aspect / markAspect() : 0.5);
}

// the mark around frame position tc (0..1, y down), blurred over "cells" dot cells.
// Not markCover(): that is 0 outside the mark's rectangle, and a blur must reach out of it. Here the position is
// held at the rectangle's border and the value fades with the distance beyond it, over the blur's width.
float cover(vec2 tc, float cells)
{
    vec2 uv = markUV(tc, markPos(), markSize());
    // one cell in the mark's own pixels: the mark's width in pixels / its width in cells
    float texels = markTexels() / (markSize() * aspect * rows) * cells;
    float lod = max(0.0, log2(texels));
    vec2 inside = clamp(uv, 0.0, 1.0);
    // how far outside, in the mark's pixels (uv.y is stretched by the mark's aspect)
    float beyond = length((uv - inside) * vec2(1.0, 1.0 / markAspect())) * markTexels();
    float a = useText ? textureLod(textTex, inside, lod).a : textureLod(logo, inside, lod).a;
    return a * exp(-beyond / max(texels * 0.5, 1.0));
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);

    // the grid drifts slowly (never quite still); g counts cells
    vec2 g = p * rows + vec2(time * 0.35, time * 0.12);
    vec2 cell = floor(g);
    vec2 home = (cell + 0.5 - vec2(time * 0.35, time * 0.12)) / rows;   // the cell's centre, centred coordinates
    vec2 homeTc = home / vec2(aspect, 1.0) + 0.5;

    // the glyph under the cell: a little blurred (the dot size) and much blurred (the colour, and how far the dots
    // reach out of the stroke). Louder = more blur: the stroke swells.
    float b = blur * (1.0 + 0.4 * lv);
    float near = cover(homeTc, b * 0.5);
    float wide = cover(homeTc, b * 2.0);

    // the dot's radius, in cells (0.5 = touching its neighbours):
    float dist = length(home);
    float drift = 0.5 + 0.5 * sin(dist * 9.0 - time * 1.1 + home.x * 4.0);   // a slow wave through the sizes
    float rb = (1.0 - beat) * 1.2;                                           // a beat: a ring running out from the centre
    float ring = beat * exp(-pow((dist - rb) / 0.07, 2.0));
    float rad = 0.06 + 0.04 * drift                                          // tiny dots everywhere, even outside
              + 0.38 * pow(min(near * (1.0 + 0.5 * lv), 1.0), 0.6) * (0.8 + 0.2 * drift) // the glyph (louder: fuller)
              + 0.10 * wide * bass                                           // bass: the dots pulse
              + 0.14 * ring;
    rad = min(rad, 0.47);   // never quite touching: the core stays a grid of dots

    // the dot: a disc around the cell's centre, its edge anti-aliased one pixel wide
    float d = length(fract(g) - 0.5);
    float aa = fwidth(g.x);
    float dotA = 1.0 - smoothstep(rad - aa, rad + aa, d);
    float halo = exp(-pow(max(d - rad, 0.0) / (0.12 + 0.1 * lv), 2.0)) * (1.0 - dotA);

    // the gradient map: outside -> faint violet, edge -> mint, core -> white with a lilac hint
    float t = clamp(mix(near, wide, 0.6), 0.0, 1.0);
    vec3 dim = vec3(0.22, 0.14, 0.38);
    vec3 c = mix(dim, edge, smoothstep(0.05, 0.4, t));
    c = mix(c, core, smoothstep(0.5, 0.85, t));
    float bright = mix(0.35, 1.0, smoothstep(0.02, 0.3, t)) * (1.0 + 0.4 * ring);

    vec3 col = bg + c * bright * (dotA + halo * glow * 0.35);
    // the big glow: the mark very blurred, in the edge colour, swelling with the level, a little more on a beat
    // (four reads a little apart: one read of so coarse a mipmap level shows its blocks)
    vec2 o = vec2(b * 2.5 / rows) / vec2(aspect, 1.0);
    float bloom = 0.25 * (cover(tc + o, b * 8.0) + cover(tc - o, b * 8.0)
                        + cover(tc + vec2(o.x, -o.y), b * 8.0) + cover(tc + vec2(-o.x, o.y), b * 8.0));
    col += mix(edge, core, 0.3) * bloom * glow * (0.12 + 0.25 * lv + 0.1 * beat);
    outColor = vec4(finish(col, p, 0.6), 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16o-halftone-glow",
  title: "16o · Halftone glow",
  intro: `After a Blender loop of a halftone letter. One huge letter (or the logo) as a dense grid of round dots: big
    and white-lilac deep in the stroke, shrinking and turning mint towards its edges, tiny violet dots in the dark
    around it, all glowing. A slow wave runs through the dot sizes and the grid drifts. Loud = the stroke swells;
    the bass makes the dots pulse; every beat sends a ring of bigger dots out from the centre.`,
  frag: FRAG,
  values: { rows: 90, size: 0.9, blur: 3, glow: 1, useText: false, ...vec3("core", [0.9, 0.84, 1.0]), ...vec3("edge", [0.35, 1.0, 0.75]), ...vec3("bg", [0.012, 0.01, 0.02]) },
  mark: { logo: "neoscon", text: "a" },
  notes: {
    audio: `The level blurs the letter more (the stroke swells, the glow grows); the bass makes the dots pulse;
      every beat sends a ring of bigger, brighter dots out from the centre.`,
    shader: `main() cuts the frame into cells (rows); each cell reads the mark twice through cover(): a little
      blurred for the dot size, more blurred for the colour (core / edge / outside: a gradient map). cover() picks a
      mipmap level a few cells wide, so the blur costs nothing. A last cover() gives the wide glow.
      Controls: rows (dot density), size, blur (how far the dots fade out of the stroke), glow, core, edge, bg.
      Cost: four texture reads and a little arithmetic per pixel: cheap.`,
  },
  still: 60,
}];
