//! The mixer's shaders: one triangle that covers the screen, a texture times a weight, a texture scaled up.

pub(super) const VERT: &str = "#version 300 es
out vec2 uv;
void main() {
    // one triangle that covers the screen, no vertex buffer needed
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

pub(super) const FRAG_WEIGHTED: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform float weight;
in vec2 uv;
out vec4 outColor;
void main() {
    outColor = texture(tex, uv) * weight;
}";

/// A smaller render scaled up (bilinear), optionally with a fine noise (triangular, about ±1.5 of 255) so that soft
/// gradients show no steps; scaled by alpha, so premultiplied colour stays within its alpha (keys stay clean).
pub(super) const FRAG_UP: &str = "#version 300 es
precision highp float;
uniform sampler2D tex;
uniform float dither;
uniform float seed;
in vec2 uv;
out vec4 outColor;
float hash(vec2 p) {
    p = fract(p * vec2(443.897, 441.423) + seed);
    p += dot(p, p.yx + 19.19);
    return fract((p.x + p.y) * p.x);
}
void main() {
    vec4 c = texture(tex, uv);
    float n = hash(gl_FragCoord.xy) + hash(gl_FragCoord.yx + 7.13) - 1.0;
    c.rgb = clamp(c.rgb + n * dither * 1.5 / 255.0 * c.a, 0.0, 1.0);
    outColor = c;
}";
