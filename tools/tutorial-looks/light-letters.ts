// Idea 4 of the owner's list: letters of light. Two looks:
//   16q Light particles: the mark (logo or "LIGHT") made of thousands of glittering golden particles, a light behind
//       it throwing god rays between the letters, sparks flying out.
//   16r LED dot matrix: a wall of round amber LEDs; the mark lights up as blocky pixels, beams of light shoot out of
//       clusters of dots on the beat, the spectrum runs as an equaliser through the dim dots.
import { AUDIO_HEAD, LOOK_GLSL, MARK_GLSL, MARK_HEAD, vec3, type Look } from "./look.ts";

// ---- 16q · Light particles -------------------------------------------------------------------------------------

const PARTICLES_FRAG = AUDIO_HEAD + MARK_HEAD + `UNI float size;    // range 0.3 1    how wide the mark is (share of the frame's width)
UNI float density; // range 60 220   particle rows over the frame's height: more = finer, denser letters
UNI float rays;    // range 0 1.5    how far the god rays reach
UNI float shine;   // range 0 3      how bright the light behind the letters is
UNI float sparks;  // range 0 1      how many sparks fly out
UNI vec3 colA;     // color          the particles
UNI vec3 colB;     // color          the light and its rays
UNI vec3 bg;       // color          the dark behind everything
` + LOOK_GLSL + MARK_GLSL + `
// How much of the mark lies at a frame position (tc: 0..1, y up). texels: how blurred (in the mark's own pixels);
// a blurred read is a mipmap level, so it costs one texture read whatever the blur.
float mark(vec2 tc, float texels) { return markCover(markUV(tc, vec2(0.5), size), texels); }

// ONE LAYER OF PARTICLES.
// No particle list: the frame is cut into a grid of cells, n rows high, and every cell holds one particle at a random
// spot of its own (a hash of the cell). The particle asks the mark "am I inside you?" and only shows if so.
// Inside the letters nearly every cell has its particle; at the edges, where the mark covers only part of the cell,
// fewer do: the letters fray a little, like the reference.
// burst: the whole layer is drawn a little bigger around the centre (1 = at rest). Each layer bursts by its own amount,
// so on a beat the particles fly out of the letters at different speeds and fall back as the beat fades.
// The trick for drawing it: instead of moving the particles, shrink the place we look at (q) by the same amount.
vec3 particles(vec2 tc, float n, float burst, float seed, float shimmer)
{
    vec2 q = (tc - 0.5) / burst + 0.5;
    vec2 g = q * vec2(aspect, 1.0) * n;                 // grid space: one unit = one cell
    vec2 cell = floor(g);
    float h1 = hash(cell + seed), h2 = hash(cell + seed + 5.1), h3 = hash(cell + seed + 9.3), h4 = hash(cell + seed + 2.7);
    // the particle's spot in its cell, drifting a little (kept inside the cell: we only look at our own cell)
    vec2 home = vec2(0.3) + 0.4 * vec2(h1, h2) + 0.1 * sin(time * (0.5 + h3) + vec2(h1, h2) * 6.2832);
    vec2 at = (cell + home) / n / vec2(aspect, 1.0);     // where the particle sits in the frame, at rest
    // how much of the cell the mark covers (a mip level as big as one cell, so thin strokes still get particles)
    float cover = mark(at, markTexels() / (size * aspect * n));
    float keep = step(h3, smoothstep(0.03, 0.5, cover));
    // brightness: most particles middling, a few very bright (pow pushes the hash towards 0)
    float bright = 0.25 + 0.75 * pow(h4, 2.5);
    // twinkle: each particle on its own slow sine; the bass adds a fast flicker (shimmer)
    float tw = 0.6 + 0.4 * sin(time * (1.0 + 3.0 * h1) + h2 * 6.2832);
    tw *= 1.0 + shimmer * sin(time * (20.0 + 15.0 * h2) + h1 * 6.2832);
    // the particle: a small sharp dot and a soft halo (both fit in the cell)
    float d = length(g - cell - home);
    float r = 0.12 + 0.12 * h2;
    float dotv = exp(-d * d / (r * r)) + 0.22 * exp(-d * d / 0.04);
    // the brightest ones are nearly white: hot glitter
    vec3 c = mix(colA, vec3(1.0, 0.96, 0.85), pow(bright, 3.0));
    return c * dotv * bright * tw * keep;
}

// THE GOD RAYS: shafts of light from the source c in all directions, shadowed by the letters.
// Shafts: noise read on a circle (the direction away from c), so it wraps round without a seam; two sizes of it,
// sharpened by pow, give thin bright shafts and wide soft ones. The noise turns slowly.
// Shadow: walk 24 steps from the pixel back to the light and add up how much mark lies on the way (blurred, so the
// shadows are soft). exp(-sum) is how much light gets through: behind a letter the rays break, between them they stream.
vec3 godRays(vec2 tc, vec2 c, float len)
{
    vec2 d = (tc - c) * vec2(aspect, 1.0);
    float r = length(d);
    vec2 dir = d / max(r, 1e-4);
    float t = time * 0.03;
    float shafts = 0.35 * pow(vnoise(dir * 4.0 + vec2(t, -t) + 3.0), 2.0) + 0.9 * pow(vnoise(dir * 13.0 - vec2(t, t) * 2.0), 5.0)
                 + 0.6 * pow(vnoise(dir * 31.0 + t * 3.0 + 9.0), 9.0);
    float blocked = 0.0;
    float jitter = hash(tc * 911.0 + fract(time)) / 24.0;   // a different start every pixel and frame: no visible steps
    for (int i = 0; i < 24; i++)
    {
        float k = float(i) / 24.0 + jitter;
        blocked += mark(mix(tc, c, k), 24.0);
    }
    float through = exp(-blocked * 0.45);
    float fall = exp(-r / max(len, 0.02));               // longer rays when len grows (level, the rays control)
    return colB * shafts * fall * through;
}

// THE SPARKS: streaks flying out from the light. Like 16f Burst, but always running: the circle round c is cut into
// n slices; every slice has one spark that flies out from near the centre to the edge and starts again (fract of
// time), each at its own speed and phase. A streak trails behind its head. Most slices stay empty (step at the end).
float sparksAt(vec2 p, float n, float seed, float speed)
{
    float r = length(p);
    float fa = (atan(p.y, p.x) / 6.2832 + 0.5) * n + hash(vec2(seed, n));
    float id = mod(floor(fa), n);
    float h = hash(vec2(id, seed));
    float age = fract(time * speed * (0.3 + 0.7 * h) + hash(vec2(id, seed + 1.0)));
    float go = 0.08 + 1.1 * age * age;                  // speeding up as they fly out, like towards the viewer
    float side = abs(fract(fa) - 0.5) * 6.2832 * r / n;  // distance across the slice to its middle line
    float back = go - r;                                 // > 0: behind the head
    float trail = 0.02 + 0.2 * age;
    float head = exp(-(side * side + back * back) / 0.00002);
    float tail = step(0.0, back) * (1.0 - smoothstep(0.0, trail, back)) * exp(-side * side / 0.000003);
    float life = smoothstep(0.0, 0.15, age) * (1.0 - smoothstep(0.7, 1.0, age));
    return (head * 1.4 + tail * 0.5) * life * step(1.0 - sparks * 0.5, hash(vec2(id, seed + 2.0)));
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);       // y up, so the mark stands upright
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);             // centred, y -0.5..0.5
    vec2 c = vec2(0.5) + vec2(sin(time * 0.21) * 0.03, cos(time * 0.17) * 0.02);   // the light, swaying a little
    float lv = clamp(level, 0.0, 1.5);

    // 1. the dark, a warm glow round the light, the light itself (brighter when loud)
    vec2 pc = (tc - c) * vec2(aspect, 1.0);
    float rc = length(pc);
    float light = shine * (0.7 + 0.8 * lv + 0.4 * beat);
    vec3 col = bg + colB * 0.08 * exp(-rc * 2.5);
    col += colB * light * (0.45 * exp(-rc * rc / 0.02) + 0.2 * exp(-rc * 7.0));
    col += vec3(1.0, 0.9, 0.7) * light * 0.6 * exp(-rc * rc / 0.0015);

    // 2. the god rays round it: longer and brighter when loud
    col += godRays(tc, c, rays * (0.25 + 0.3 * lv)) * light * 0.9;

    // 3. the letters stand dark in front of the light (they hide it), with a faint warm glow inside
    float inMark = mark(tc, 4.0);
    col *= 1.0 - 0.45 * inMark;
    col += colA * (0.05 * mark(tc, 48.0) + 0.1 * inMark) * (1.0 + lv);

    // 4. the particles: three layers (fine, middle, coarse). On a beat they burst out of the letters; the coarse ones
    //    (nearer, bigger) fly furthest. The bass lets them shimmer.
    float shimmer = 0.35 * clamp(bass, 0.0, 1.0);
    float b = beat * beat;
    float glitter = 1.1 + 0.6 * lv;
    col += glitter * particles(tc, density, 1.0 + 0.03 * b, 1.0, shimmer);
    col += glitter * 0.9 * particles(tc, density * 0.62, 1.0 + 0.08 * b, 17.0, shimmer);
    col += glitter * 1.2 * particles(tc, density * 0.38, 1.0 + 0.16 * b, 41.0, shimmer);

    // 5. a starfield of faint dust everywhere (a sparse cell grid: one dot in one of every eight cells)
    vec2 sg = tc * vec2(aspect, 1.0) * 70.0;
    vec2 sc = floor(sg);
    vec2 sh = vec2(hash(sc + 3.3), hash(sc + 8.8)) * 0.6 + 0.2;
    float star = exp(-dot(sg - sc - sh, sg - sc - sh) / 0.004) * step(0.88, hash(sc + 1.7));
    col += vec3(1.0, 0.85, 0.6) * star * (0.35 + 0.3 * sin(time * 2.0 + hash(sc) * 6.2832));

    // 6. sparks flying out from the light: two layers; brighter on the beat
    float s = sparksAt(pc, 70.0, 3.0, 0.25) + 0.7 * sparksAt(pc, 120.0, 11.0, 0.18);
    col += mix(colB, vec3(1.0, 0.9, 0.75), 0.5) * s * (0.8 + 0.6 * lv + 0.8 * beat);

    outColor = vec4(finish(col, p, 0.7), 1.0);
}`;

// ---- 16r · LED dot matrix --------------------------------------------------------------------------------------

const DOTS_FRAG = AUDIO_HEAD + MARK_HEAD + `UNI float rows;    // range 20 90    LED rows over the frame's height
UNI float size;    // range 0.3 1    how wide the mark is (share of the frame's width)
UNI float beams;   // range 0 2      how strong the beams out of the dots are
UNI float blocks;  // range 0 1      how many moving pixel blocks light up beside the mark
UNI float glow;    // range 0 1      the soft glow round every lit dot
UNI vec3 colA;     // color          the LEDs
UNI vec3 colB;     // color          the beams
UNI vec3 bg;       // color          the dark between the dots
` + LOOK_GLSL + MARK_GLSL + `
// A cluster of LEDs that fires a beam: where (frame position, on a dot's centre) and how strong (0 = not firing).
// Up to five at once: three on the beat, two slow ones that come and go by themselves (silence keeps living).
// They are worked out once per pixel in main() and stored here.
vec2 srcAt[5];
float srcOn[5];

// a dot's centre (frame position 0..1) from a grid position
vec2 dotCentre(vec2 cell) { return (cell + 0.5) / rows / vec2(aspect, 1.0); }

// Pick a cluster: a random dot somewhere on the mark's area (r: two random numbers). The mark sits in the middle,
// size wide; we pick inside its box so the beams mostly come out of the letters (and light the dots round them anyway).
vec2 pickSource(vec2 r)
{
    vec2 box = vec2(size, size * aspect / markAspect());   // the mark's width and height in frame units
    vec2 tc = vec2(0.5) + (r - 0.5) * box * vec2(0.9, 0.8);
    return dotCentre(floor(tc * vec2(aspect, 1.0) * rows));
}

// ONE BEAM: a bundle of thin straight streaks fanning out of the cluster at s, like light from a dot coming towards
// the camera. Streaks are noise read on the circle round s (the direction away from s), sharpened by a high pow:
// only the peaks remain, thin bright lines. They fan out away from the frame's centre (a vanishing point at the camera
// sees beams near the edge tilt outward) and fade with distance; a bright core sits on the cluster.
vec3 beam(vec2 tc, vec2 s, float strength, float seed)
{
    vec2 d = (tc - s) * vec2(aspect, 1.0);
    float r = length(d);
    vec2 dir = d / max(r, 1e-4);
    vec2 away = normalize((s - 0.5) * vec2(aspect, 1.0) + vec2(0.0, 0.001));
    float fan = 0.25 + 0.75 * smoothstep(-0.3, 0.7, dot(dir, away));
    float streaks = pow(vnoise(dir * 18.0 + seed), 6.0) * 2.5 + pow(vnoise(dir * 47.0 + seed * 3.1), 10.0) * 4.0
                  + 0.15 * vnoise(dir * 6.0 + seed);
    float len = 0.2 + 0.25 * strength;
    float body = streaks * fan * exp(-r / len) * smoothstep(0.0, 0.02, r);
    float core = exp(-r * r / 0.0012) * 1.5;
    return colB * strength * (body + core);
}

void main()
{
    vec2 tc = vec2(texCoord.x, 1.0 - texCoord.y);       // y up: the mark stands upright
    vec2 p = (tc - 0.5) * vec2(aspect, 1.0);
    float lv = clamp(level, 0.0, 1.5);

    // THE CLUSTERS THAT FIRE.
    // Beat clusters: the frame knows no beat counter, but it can be worked out: beat falls from 1 to 0 in 0.5 s, so the
    // last beat was at time - (1 - beat) * 0.5. That moment, rounded to a quarter second, is a number that stays the
    // same for the whole beat and is new on the next one: hash it, and every beat fires from new places.
    float lastBeat = floor((time - (1.0 - beat) * 0.5) * 4.0 + 0.5);
    for (int k = 0; k < 3; k++)
    {
        float fk = float(k);
        srcAt[k] = pickSource(vec2(hash1(lastBeat * 3.1 + fk), hash1(lastBeat * 7.7 + fk + 0.5)));
        srcOn[k] = beams * beat * beat * (0.7 + 0.6 * lv) * step(fk, 0.5 + 2.0 * lv);   // quiet: one beam, loud: three
    }
    // Slow clusters: each lives 4 s (a slot), swells in and out (sin squared), new place each slot; the two are half a
    // slot apart, so there is nearly always one gently beaming, even in silence.
    for (int k = 3; k < 5; k++)
    {
        float fk = float(k);
        float slot = time * 0.25 + fk * 0.5;
        float id = floor(slot);
        float s = sin(3.1416 * fract(slot));
        srcAt[k] = pickSource(vec2(hash1(id * 5.3 + fk), hash1(id * 2.9 + fk + 0.3)));
        srcOn[k] = beams * 0.7 * s * s;
    }

    // THE DOT GRID: rows dots high; each pixel looks only at its own dot.
    vec2 g = tc * vec2(aspect, 1.0) * rows;
    vec2 cell = floor(g);
    vec2 f = g - cell - 0.5;                             // position inside the dot's cell, -0.5..0.5
    vec2 home = dotCentre(cell);
    float h = hash(cell);

    // 1. the mark: each dot asks how much of its own area the mark covers (a mip level as big as one dot):
    //    blocky pixel letters, thin strokes still light their dot
    float m = smoothstep(0.06, 0.3, markCover(markUV(home, vec2(0.5), size), markTexels() / (size * aspect * rows)));
    // 2. moving pixel blocks: a coarse grid (blocks of 4 x 3 dots), each block lit where a slowly drifting noise is
    //    high: blocky shapes wander across the wall, like a matrix display running its own animation
    vec2 bc = floor(cell / vec2(4.0, 3.0));
    float blk = step(0.74, vnoise(bc * 0.45 + vec2(time * 0.35, sin(time * 0.1) * 2.0))) * blocks * (1.0 - m);
    // 3. the equaliser: the spectrum (low on the left, high on the right) as columns rising from the bottom, in the dots
    //    outside the mark; each column is 2 dots wide
    float colX = floor(cell.x * 0.5) * 2.0 / (rows * aspect);
    float eq = step(home.y, spectrum(colX) * 0.85) * (1.0 - m);
    // 4. the dots round a firing cluster light up with it (so beams always come out of lit dots)
    float cl = 0.0;
    for (int k = 0; k < 5; k++)
        cl += srcOn[k] * smoothstep(2.6, 0.8, length((home - srcAt[k]) * vec2(aspect, 1.0) * rows));

    // how bright this dot is: off dots stay faintly visible (the wall is there), some lit dots flicker dim now and then
    float flick = 0.55 + 0.45 * step(0.08, hash(cell + floor(time * 2.0 + h * 3.0)));
    float on = m * flick * (0.75 + 0.35 * lv) + blk * 0.45 + eq * 0.4 + min(cl, 1.5);
    float lum = 0.045 + 0.05 * h + on;

    // the dot itself: a round LED, a hot centre, a dark gap between dots
    float d = length(f);
    float aa = fwidth(g.y);
    float disc = 1.0 - smoothstep(0.34 - aa, 0.34 + aa, d);
    float hot = exp(-d * d / 0.025);
    vec3 led = mix(colA * 0.55, colA, smoothstep(0.0, 0.6, on));
    led = mix(led, vec3(1.0, 0.93, 0.75), smoothstep(0.7, 1.4, on) * hot);   // very bright LEDs burn nearly white
    vec3 col = bg + led * lum * disc * (0.75 + 0.5 * hot);
    // glow: a soft halo round lit dots (stays inside the cell, so neighbours do not need to be asked)
    col += colA * glow * on * 0.35 * exp(-d * d / 0.09);
    // a big soft glow under the lit mark, so the wall looks lit from inside
    col += colA * 0.08 * markCover(markUV(tc, vec2(0.5), size), 64.0) * (1.0 + lv);

    // THE BEAMS on top of everything
    for (int k = 0; k < 5; k++)
        if (srcOn[k] > 0.001) col += beam(tc, srcAt[k], srcOn[k], dot(srcAt[k], vec2(91.7, 37.3)));

    outColor = vec4(finish(col, p, 0.6), 1.0);
}`;

export const LOOKS: Look[] = [
  {
    name: "16q-light-particles",
    title: "16q · Light particles",
    intro: `After a Blender loop of the word LIGHT made of glowing particles: the logo (or a text, useText in SEL) built from thousands
      of small golden particles, each twinkling on its own. Behind the letters a warm light throws god rays in all directions;
      the letters stand in its way, so the rays stream out between them. Sparks fly out of the light, a faint starfield all round.
      On a beat the particles burst out of the letters and fall back; loud = brighter light and longer rays; the bass lets the particles shimmer.`,
    frag: PARTICLES_FRAG,
    values: {
      size: 0.8, density: 140, rays: 0.9, shine: 1.0, sparks: 0.6, useText: false,
      ...vec3("colA", [1.0, 0.72, 0.32]), ...vec3("colB", [1.0, 0.45, 0.12]), ...vec3("bg", [0.025, 0.014, 0.008]),
    },
    mark: { logo: "neoscon", text: "LIGHT" },
    notes: {
      audio: "beat: the particles burst out of the letters and fall back, the sparks flare. level: the light behind gets brighter and its rays longer. bass: the particles shimmer.",
      shader: `Open Fragment Code. main() paints in layers: the light and its glow, godRays() (noise on a circle for the shafts, a 24-step walk to
        the light for the letters' shadows), the letters dark in front, three layers of particles(), a starfield, sparksAt().
        particles(): every grid cell holds one particle that shows only where the mark is (markCover at the cell's size); a beat scales the layer up.
        Controls: size (the mark), density (particle rows: finer letters), rays (their reach), shine (the light), sparks, colA particles, colB light, bg.
        Cost: about 33 texture reads a pixel (24 for the shadows), fine at 1080p50.`,
    },
    still: 60,
  },
  {
    name: "16r-light-dots",
    title: "16r · LED dot matrix",
    intro: `After a Blender loop of an LED dot-matrix wall: a grid of round amber LEDs, the logo (or a text, useText in SEL) lit in blocky
      pixels, blocks of light wandering beside it. On every beat beams of thin light streaks shoot out of a few clusters of dots
      towards the viewer, from new places each beat; in silence a slow beam comes and goes now and then.
      The spectrum rises as an equaliser in the dim dots; loud = brighter dots and more beams.`,
    frag: DOTS_FRAG,
    values: {
      rows: 48, size: 0.8, beams: 1.0, blocks: 0.4, glow: 0.6, useText: false,
      ...vec3("colA", [1.0, 0.62, 0.18]), ...vec3("colB", [1.0, 0.75, 0.4]), ...vec3("bg", [0.012, 0.008, 0.006]),
    },
    mark: { logo: "neoscon", text: "LIGHT" },
    notes: {
      audio: "beat: beams fire from up to three clusters of dots, new places each beat (more of them when loud). level: the dots get brighter. spectrum: equaliser columns in the dim dots outside the mark.",
      shader: `Open Fragment Code. main() first picks the clusters that fire (srcAt / srcOn): three on the beat (the beat's moment, hashed:
        new places each beat), two slow ones (each lives 4 s, half a slot apart: silence still gets a slow beam). Then the dot grid: each pixel asks its own dot how lit it is
        (the mark at the dot's size, moving blocks from noise, the equaliser from spectrum(), the clusters), draws a round LED with a hot centre,
        and beam() adds the streaks (noise on a circle, sharpened). Controls: rows (dot size), size (the mark), beams, blocks, glow, colA LEDs, colB beams, bg.
        Cost: 2 texture reads and up to 5 beams (6 noise reads each) a pixel: cheap.`,
    },
    still: 120,
  },
];
