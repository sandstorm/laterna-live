// The audio looks of the showcase (16n and on): each is one CustomShader_v2 that gets the room's sound, the time and,
// if it wants, a logo or a text. This file is what they share: the shape of a look (`Look`), the uniforms the frame
// feeds them (`AUDIO_HEAD`, `MARK_HEAD`), GLSL helpers and the brand colours. tools/tutorial-show.ts builds the patch
// around a look (`audioLook` there): audio analysis, logo and text textures, the shader, a fullscreen rectangle.
//
// A look file (tools/tutorial-looks/<name>.ts) exports one `Look` per patch. Its fragment code starts with
// AUDIO_HEAD (+ MARK_HEAD when it shows a logo or text), then its own uniforms (SEL controls), then the code.
import type { PortValue } from "../../conformance/lib/patch.ts";

export type Look = {
  /** the patch's folder in shows/showcase/looks, "16n-ripple-mark" */
  name: string;
  /** "16n · Ripple text": the patch's first comment and the guide's heading */
  title: string;
  /** what it shows and how it reacts, three or four sentences (the patch's intro comment) */
  intro: string;
  /** the whole fragment code: AUDIO_HEAD (+ MARK_HEAD) + own uniforms + GLSL */
  frag: string;
  /** the shader's own uniforms' start values (SEL controls); colours via vec3("name", rgb) */
  values: Record<string, PortValue>;
  /** shows a logo or a text (MARK_HEAD): the logo is a Texture_v3 image control, the text a text control,
   *  `useText` switches between them */
  mark?: { logo: "neoscon" | "sandstorm"; text: string };
  /** more images for the shader: uniform name -> a file in tools/tutorial-looks/assets/. Each becomes a Texture_v3
   *  (an image control in SEL, mipmapped) linked to `UNI sampler2D <name>`, its width / height to `<name>Aspect`
   *  if the code declares that */
  images?: Record<string, string>;
  /** notes in the patch: what the sound does here, and a reading guide to the shader code */
  notes: { audio: string; shader: string };
  /** the frame (at 60 per second) of the guide's still; default 60 */
  still?: number;
};

/** Uniforms the frame links into every look (hidden: no SEL controls). The frame links each of them that the code
 *  declares; a look that needs only some may leave the others out. */
export const AUDIO_HEAD = "IN vec2 texCoord;\n" + `UNI float time;   // hidden: seconds since the patch started
UNI float aspect; // hidden: width / height of the frame
UNI float level;  // hidden: loudness, smoothed (fast up, slow down), x 4: 0 silence, ~1 loud, can exceed 1
UNI float energy; // hidden: the level over a longer stretch: rises in ~3 s, falls back in ~8 s (builds up)
UNI float bass;   // hidden: the kick / bass band (~100 Hz), 0..1, fast up, falls in ~0.3 s
UNI float beat;   // hidden: 1 on each bass beat, falling to 0 in 0.5 s (an envelope); 0 between beats
UNI sampler2D fft; // the spectrum: one row, x 0..1 = low..high frequencies (linear), values 0..255 (float texture)
`;

/** Uniforms of a look with a logo or a text (both textures come in; useText picks one: a switch in SEL) */
export const MARK_HEAD = `UNI sampler2D logo;   // the logo (alpha = its shape), mipmapped
UNI float logoAspect; // hidden
UNI sampler2D textTex; // the text, white on transparent, mipmapped
UNI float textAspect; // hidden
UNI bool useText;     // off: the logo, on: the text
`;

/** GLSL every look can use: hashes, value noise, fbm, the spectrum, the vignette and grain finish */
export const LOOK_GLSL = `
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float hash1(float n) { return fract(sin(n * 91.345) * 47453.5453); }
float vnoise(vec2 p)
{
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p)
{
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) { s += a * vnoise(p); p = p * 2.03 + 17.0; a *= 0.5; }
    return s;
}
// the spectrum at f (0 = lowest, 1 = highest), 0..1; f is bent (pow) so the bass and mids get most of the range
float spectrum(float f)
{
    return clamp(texture(fft, vec2(pow(clamp(f, 0.0, 1.0), 1.8) * 0.6 + 0.002, 0.5)).r / 255.0, 0.0, 1.0);
}
// vignette and a little grain: depth, and no banding in dark gradients on big screens. p: centred, y -0.5..0.5
vec3 finish(vec3 col, vec2 p, float strength)
{
    col *= 1.0 - strength * smoothstep(0.35, 0.95, length(p * vec2(0.75, 1.0)));
    return col + (hash(p * 811.0 + fract(time) * 31.0) - 0.5) * 0.02;
}
`;

/** GLSL for looks with MARK_HEAD: the logo or text as a shape, placed in the frame */
export const MARK_GLSL = `
float markAspect() { return useText ? textAspect : logoAspect; }
// where a frame position (0..1, y up) lies on the mark (0..1 inside): centred at pos, "size" of the frame's width wide
vec2 markUV(vec2 tc, vec2 pos, float size)
{
    float w = size * aspect;
    return (tc - pos) * vec2(aspect, 1.0) / vec2(w, w / markAspect()) + 0.5;
}
// the mark's alpha at uv (0 outside)
float markAlpha(vec2 uv)
{
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return 0.0;
    return useText ? texture(textTex, uv).a : texture(logo, uv).a;
}
// how much of an area "texels" mark pixels wide the mark covers (a mipmap level: blurred, cheap), 0 outside
float markCover(vec2 uv, float texels)
{
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) return 0.0;
    float lod = max(0.0, log2(texels));
    return useText ? textureLod(textTex, uv, lod).a : textureLod(logo, uv, lod).a;
}
// the mark's width in its own pixels (for markCover's "texels")
float markTexels() { return useText ? float(textureSize(textTex, 0).x) : float(textureSize(logo, 0).x); }
`;

// ---- brand colours (from neos.io and sandstorm.de, for dark backgrounds) ---------------------------------------

export const hex = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
/** neos.io: navy to royal blue, cyan, purple, yellow, green */
export const NEOS = { navy: hex("#2a2550"), blue: hex("#0d1abf"), cyan: hex("#5fcbf5"), purple: hex("#5b35a8"), yellow: hex("#e9c440"), green: hex("#5db54c") };
/** sandstorm.de: sand, cream, coral, petrol; a warm dark and a petrol dark for backgrounds */
export const SAND = { sand: hex("#efc674"), cream: hex("#fbefd5"), coral: hex("#c9605b"), petrol: hex("#42768f"), dark: hex("#14110d"), deep: hex("#0b1a22") };
/** a colour as the three ports of a CustomShader vec3 uniform */
export const vec3 = (name: string, c: number[]) => ({ [`${name} X`]: c[0], [`${name} Y`]: c[1], [`${name} Z`]: c[2] });

/** The laterna camera v1, the standard every look with a 3D camera follows (the switcher finds a scene with all eight controls,
 *  the Timelines editor keys and flies them): cameraSet() once per pixel, then cameraRay(uv) per ray. */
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
