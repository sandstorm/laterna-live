//! The conversion's shader: a triangle over the target, each pixel fetched from the planes and turned into RGBA.
//! FETCH and SAMPLER differ between 2D and rectangle textures (an IOSurface binds as a rectangle).

pub(super) const VERTEX: &str = "#version 300 es
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
";

/// The conversion; FETCH and SAMPLER differ between 2D and rectangle textures.
pub(super) const FRAGMENT: &str = "
precision highp float;
precision highp int;
uniform highp SAMPLER p0;
uniform highp SAMPLER p1;
uniform highp SAMPLER p2;
uniform highp SAMPLER p3;
uniform int kind;     // 0: Y, U, V planes; 1: Y, interleaved UV; 2: RGBA
uniform int packing;  // 0: bytes; 1: 16 bit as two bytes; 2: 16 bit
uniform bool alpha;   // an A plane after the others
uniform bool swap_rb;
uniform bool flip;
uniform float scale;  // a raw sample to 8-bit units
uniform vec4 size;    // picture w, h; chroma plane w, h
uniform vec3 offset;
uniform mat4 matrix;
out vec4 color;

// the raw samples of a texel (0..255, or 0..65535)
vec2 raw(vec4 t) {
    if (packing == 0) return t.rg * 255.0;
    if (packing == 2) return t.rg * 65535.0;
    vec4 b = floor(t * 255.0 + 0.5);
    return vec2(b.r + b.g * 256.0, b.b + b.a * 256.0);
}

vec2 chroma_at(ivec2 q) {
    return kind == 1 ? raw(FETCH(p1, q)) : vec2(raw(FETCH(p1, q)).x, raw(FETCH(p2, q)).x);
}

// chroma at a luma pixel: bilinear between the chroma samples' centres
vec2 chroma(ivec2 p) {
    vec2 c = (vec2(p) + 0.5) * size.zw / size.xy - 0.5;
    ivec2 i = ivec2(floor(c));
    vec2 f = c - floor(c);
    ivec2 hi = ivec2(size.zw) - 1;
    ivec2 a = clamp(i, ivec2(0), hi);
    ivec2 b = clamp(i + 1, ivec2(0), hi);
    vec2 top = mix(chroma_at(a), chroma_at(ivec2(b.x, a.y)), f.x);
    vec2 bottom = mix(chroma_at(ivec2(a.x, b.y)), chroma_at(b), f.x);
    return mix(top, bottom, f.y);
}

void main() {
    ivec2 p = ivec2(gl_FragCoord.xy);
    if (flip) p.y = int(size.y) - 1 - p.y;
    if (kind == 2) {
        vec4 t = FETCH(p0, p);
        color = swap_rb ? t.bgra : t;
        return;
    }
    vec3 yuv = vec3(raw(FETCH(p0, p)).x, chroma(p)) * scale;
    vec3 rgb = (matrix * vec4(yuv - offset, 0.0)).rgb / 255.0;
    float a = 1.0;
    if (alpha) a = raw(kind == 1 ? FETCH(p2, p) : FETCH(p3, p)).x * scale / 255.0;
    color = clamp(vec4(rgb, a), 0.0, 1.0);
}
";
