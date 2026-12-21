/*{
  "ISFVSN": "2",
  "DESCRIPTION": "Liquid marble: domain-warped noise flowing like ink in water",
  "CREDIT": "Laterna Live, NeosCon (domain warping after Inigo Quilez)",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.12, "MIN": 0.0, "MAX": 1.0},
    {"NAME": "scale", "TYPE": "float", "DEFAULT": 2.2, "MIN": 0.5, "MAX": 6.0},
    {"NAME": "warp", "TYPE": "float", "DEFAULT": 4.0, "MIN": 0.0, "MAX": 8.0},
    {"NAME": "colBg", "TYPE": "color", "DEFAULT": [0.149, 0.133, 0.294, 1.0]},
    {"NAME": "colA", "TYPE": "color", "DEFAULT": [0.72, 0.72, 0.77, 1.0]},
    {"NAME": "colB", "TYPE": "color", "DEFAULT": [0.06, 0.45, 0.55, 1.0]},
    {"NAME": "contrast", "TYPE": "float", "DEFAULT": 1.0, "MIN": 0.3, "MAX": 2.0}
  ]
}*/

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
    float v = 0.0, a = 0.5;
    mat2 r = mat2(0.8, 0.6, -0.6, 0.8);
    for (int i = 0; i < 6; i++) { v += a * noise(p); p = r * p * 2.03; a *= 0.5; }
    return v;
}

void main() {
    vec2 p = (gl_FragCoord.xy - 0.5 * RENDERSIZE) / RENDERSIZE.y * scale;
    float t = TIME * speed;
    vec2 q = vec2(fbm(p + vec2(0.0, 0.3 * t)), fbm(p + vec2(5.2, 1.3)));
    vec2 r = vec2(fbm(p + warp * q + vec2(1.7, 9.2) + 0.6 * t), fbm(p + warp * q + vec2(8.3, 2.8) + 0.5 * t));
    float f = fbm(p + warp * r);
    float m = clamp((f - 0.5) * contrast + 0.5, 0.0, 1.0);
    vec3 col = mix(colBg.rgb, colA.rgb, smoothstep(0.2, 0.9, m));
    // thin veins along the folds
    float veins = smoothstep(0.03, 0.0, abs(length(r) - 0.9)) * 0.8;
    col = mix(col, colB.rgb, veins + 0.35 * smoothstep(0.6, 1.2, length(q)));
    col += (hash(gl_FragCoord.xy + fract(TIME) * 61.0) - 0.5) / 255.0;
    gl_FragColor = vec4(col, 1.0);
}
