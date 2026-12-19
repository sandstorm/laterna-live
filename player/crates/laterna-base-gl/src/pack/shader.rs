//! The pack shader: one fragment per output texel, writing four output bytes (BGRA, key, or 2vuy YUV).

pub(super) const VERT: &str = "#version 300 es
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

pub(super) const FRAG: &str = "#version 300 es
precision highp float;
precision highp int;
uniform highp sampler2D src;
uniform int mode; // 0 BGRA, 1 BGRA key, 2 YUV, 3 YUV key
uniform int rec601;
uniform int height;
out vec4 outColor;
ivec4 px(int x, int y) { return ivec4(floor(texelFetch(src, ivec2(x, y), 0) * 255.0 + 0.5)); }
void main() {
    int x = int(gl_FragCoord.x), y = height - 1 - int(gl_FragCoord.y);
    if (mode < 2) {
        ivec4 p = px(x, y);
        outColor = (mode == 0 ? vec4(p.b, p.g, p.r, p.a) : vec4(p.a, p.a, p.a, 255)) / 255.0;
        return;
    }
    ivec4 p0 = px(2 * x, y), p1 = px(2 * x + 1, y);
    if (mode == 3) {
        outColor = vec4(128, 16 + (p0.a * 219 + 127) / 255, 128, 16 + (p1.a * 219 + 127) / 255) / 255.0;
        return;
    }
    ivec3 ky = rec601 == 1 ? ivec3(16829, 33039, 6416) : ivec3(11966, 40254, 4064);
    ivec3 ku = rec601 == 1 ? ivec3(-9714, -19070, 28784) : ivec3(-6596, -22189, 28784);
    ivec3 kv = rec601 == 1 ? ivec3(28784, -24103, -4681) : ivec3(28784, -26145, -2639);
    int y0 = 16 + ((ky.x * p0.r + ky.y * p0.g + ky.z * p0.b + 32768) >> 16);
    int y1 = 16 + ((ky.x * p1.r + ky.y * p1.g + ky.z * p1.b + 32768) >> 16);
    ivec3 m = (p0.rgb + p1.rgb) / 2;
    int u = 128 + ((ku.x * m.r + ku.y * m.g + ku.z * m.b + 32768) >> 16);
    int v = 128 + ((kv.x * m.r + kv.y * m.g + kv.z * m.b + 32768) >> 16);
    outColor = vec4(u, y0, v, y1) / 255.0;
}";
