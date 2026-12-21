// 16n Ripple text: the logo or a word pushed through rings that spread from a point, then cut hard (a threshold),
// so the letters tear into comb-like slivers along the rings. After a Blender compositor loop (Wave Texture rings +
// noise displace where the text is sampled, then "Less Than" makes it hard-edged).
import { AUDIO_HEAD, LOOK_GLSL, MARK_GLSL, MARK_HEAD, vec3, type Look } from "./look.ts";

const FRAG = AUDIO_HEAD + MARK_HEAD + `UNI float rings; // range 20 160
UNI float speed; // range 0 3
UNI float tear; // range 0 1
UNI float size; // range 0.3 1
UNI bool dark;   // off: dark ink on pale paper, on: light on black with bloom
UNI vec3 colBg;
UNI vec3 colA;
UNI vec3 colB;
` + LOOK_GLSL + MARK_GLSL + `
// ---------------------------------------------------------------------------------------------------------------
// The idea, in four steps:
//  1. Rings: a sawtooth of the distance to a centre point. Its phase runs with time, so the rings travel outwards.
//  2. Displace: read the mark (logo or text) a little off, pushed by those rings. Each ring reads from another
//     place, so the strokes are cut into strips that no longer line up, as if a sound wave passed through them.
//  3. Tear: lower the mark's (slightly blurred) coverage more and more across each ring. Each strip of a stroke
//     tapers to a point: teeth and slivers along the rings.
//  4. Cut: everything above 0.5 is ink, the rest is paper. One hard edge, anti-aliased with fwidth().
// The colour comes last: paper, ink, and a magenta glow that bleeds out of the edges (the same field, read blurred).
// ---------------------------------------------------------------------------------------------------------------

// the centre of the rings: slightly off the middle, wandering slowly (in centred coordinates, y -0.5..0.5)
vec2 ringCentre()
{
    return vec2(-0.12 + 0.18 * sin(time * 0.11), 0.04 + 0.08 * cos(time * 0.083));
}

// where the mark sits: "size" of the frame's width wide, but never taller than 70 % of the frame (a short word)
float markSize()
{
    return min(size, 0.7 * markAspect() / aspect);
}
// its centre (pos.y smaller = lower). The text texture has room for descenders below the capitals: move it down a little,
// by a part of its height, so the capitals sit in the middle.
vec2 markPos()
{
    return vec2(0.5, useText ? 0.5 - 0.2 * markSize() * aspect / markAspect() : 0.5);
}

// the field before the cut, at centred position p. Above 0.5 = ink.
//   r, phase: distance to the ring centre and the rings' phase; push: how far the rings displace; tr: the tear amount;
//   blur: how blurred the mark is read, in its own pixels (2: sharp, 16: for the glow)
float field(vec2 p, float r, float phase, float push, float tr, float blur)
{
    // step 1: the rings as a sawtooth, -0.5..0.5 across each ring (plus a little noise: not perfectly round).
    // A sawtooth, not a sine: it jumps at the ring's border, so neighbouring rings read the mark from different places
    // and every stroke is cut into strips that no longer line up (the comb).
    vec2 dir = (p - ringCentre()) / max(r, 1e-4);
    float n = vnoise(p * 5.0 + time * 0.1) - 0.5;
    float saw = fract((r * rings - phase) / 6.2832 + n * 0.25) - 0.5;
    // step 2: displace along the radius, and a little sideways, by the sawtooth
    vec2 q = p + (dir + 0.4 * vec2(-dir.y, dir.x)) * saw * push;
    vec2 tc = q / vec2(aspect, 1.0) + 0.5;
    vec2 uv = markUV(tc, markPos(), markSize());
    // the mark barely blurred (blur 2: two of its pixels): a soft edge for the tear to eat into, thin strokes stay
    float m = markCover(uv, blur);
    // step 3: the cut rises across each ring: at its inner side the full stroke, at its outer side almost nothing.
    // So each strip of a stroke tapers to a point: slivers, like a sound wave drawn through the letters.
    float v = m - tr * 0.45 * (saw + 0.5);
    // thin arcs of the rings outside the letters (where the sawtooth jumps), near the centre only
    float arcs = smoothstep(0.4, 0.5, abs(saw)) * smoothstep(0.45, 0.02, r) * 0.8;
    return max(v, arcs);
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);

    float r = length(p - ringCentre());
    // the rings run outwards all the time, at a steady pace (time x a factor that changed with the level would jump)
    float phase = time * speed * 3.0;
    // a beat sends one strong wave out from the centre: a band of extra push at radius rb, fading as it travels
    float rb = (1.0 - beat) * 1.1;
    float wave = beat * exp(-pow((r - rb) / 0.08, 2.0));
    float push = 0.02 + 0.02 * lv + 0.05 * wave + 0.015 * bass;
    // silence: a light tear (still readable); loud: the letters break apart
    float tr = tear * (0.35 + 0.65 * clamp(lv, 0.0, 1.0)) + 0.3 * wave;

    float v = field(p, r, phase, push, tr, 2.0);
    // the same field read through a blurred mark (16 of its pixels): where the glow bleeds out
    float soft = field(p, r, phase, push, tr, 16.0);
    float aa = fwidth(v) * 0.75 + 1e-4;
    float shape = smoothstep(0.5 - aa, 0.5 + aa, v);
    // the edge glow: the blurred field round the shape, plus a wide halo of the whole mark (a coarse mipmap level)
    float near = smoothstep(0.0, 0.5, soft);
    vec2 uv = markUV(tc, markPos(), markSize());
    float halo = markCover(uv, markTexels() * 0.05);
    float glow = near * (0.75 + 0.3 * lv) + halo * 0.3 * (0.6 + 0.6 * lv) + 0.2 * wave;

    vec3 col;
    if (dark)
    {
        // light on black: white slivers, a bloom of the edge colour round them
        vec3 bgc = vec3(0.012, 0.01, 0.02);
        col = bgc + colB * glow * 0.55 + vec3(1.0) * shape * (0.85 + 0.15 * lv);
        col = finish(col, p, 0.6);
    }
    else
    {
        // dark ink on pale paper; the magenta bleeds out of the edges onto the paper (multiplied, like a print)
        vec3 pap = colBg * (0.96 + 0.04 * vnoise(p * 3.0 + time * 0.05));
        vec3 tint = mix(vec3(1.0), colB, clamp(glow, 0.0, 1.0));
        col = mix(pap * tint, colA, shape);
        // film grain, stronger than finish()'s: the reference's printed look
        col += (hash(p * 977.0 + fract(time * 7.0) * 13.0) - 0.5) * 0.06;
        col = finish(col, p, 0.25);
    }
    outColor = vec4(col, 1.0);
}`;

export const LOOKS: Look[] = [{
  name: "16n-ripple-mark",
  title: "16n · Ripple text",
  intro: `After a Blender compositor loop of a word pushed through ripples. Rings spread from a point that wanders
    slowly; the logo (or a text) is read through them and cut hard, so its strokes tear into comb-like slivers along
    the rings. Dark ink on pale lilac paper with a magenta glow at the edges; the switch dark gives light on black.
    Loud = more torn, faster rings; every beat sends a strong wave out from the centre.`,
  frag: FRAG,
  values: { rings: 110, speed: 1, tear: 0.7, size: 0.8, dark: false, useText: false, ...vec3("colBg", [0.93, 0.87, 0.93]), ...vec3("colA", [0.05, 0.03, 0.08]), ...vec3("colB", [0.95, 0.25, 0.75]) },
  mark: { logo: "neoscon", text: "NEOS" },
  notes: {
    audio: `The rings always travel outwards. The level tears the letters further apart and pushes the strips
      further; a beat sends one strong ring wave out from the centre; bass adds a little push. Silence: torn a little, readable.`,
    shader: `field() is the whole look: it reads the mark displaced by a sawtooth of the distance to ringCentre()
      (the rings: every ring reads from another place, so strokes break into strips), lowers it across each ring (the
      strips taper: the tear) and returns a number; main() cuts it at 0.5 (hard edge, anti-aliased with fwidth). The
      glow is the same field read through a blurred mark (a coarser mipmap level), plus a wide halo of the mark.
      Controls: rings (how dense), speed, tear (0 = clean letters), size, dark (the black variant), colA the ink, colB the glow at its edges, colBg the paper.
      Cost: three reads of the mark and two noises per pixel: cheap.`,
  },
  still: 60,
}];
