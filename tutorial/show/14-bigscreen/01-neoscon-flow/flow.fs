/*{
  "ISFVSN": "2",
  "DESCRIPTION": "NeosCon live background: slow flowing light in the NeosCon colours, calm enough to sit behind speakers",
  "CREDIT": "cables-native, NeosCon",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.06, "MIN": 0.0, "MAX": 0.4},
    {"NAME": "scale", "TYPE": "float", "DEFAULT": 1.6, "MIN": 0.5, "MAX": 4.0},
    {"NAME": "deep", "TYPE": "color", "DEFAULT": [0.149, 0.133, 0.294, 1.0]},
    {"NAME": "violet", "TYPE": "color", "DEFAULT": [0.42, 0.20, 0.45, 1.0]},
    {"NAME": "teal", "TYPE": "color", "DEFAULT": [0.06, 0.34, 0.45, 1.0]},
    {"NAME": "glow", "TYPE": "float", "DEFAULT": 0.35, "MIN": 0.0, "MAX": 1.0},
    {"NAME": "vignette", "TYPE": "float", "DEFAULT": 0.55, "MIN": 0.0, "MAX": 1.0}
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
    for (int i = 0; i < 5; i++) { v += a * noise(p); p = r * p * 2.02; a *= 0.5; }
    return v;
}

void main() {
    vec2 uv = isf_FragNormCoord;
    vec2 p = (gl_FragCoord.xy - 0.5 * RENDERSIZE) / RENDERSIZE.y * scale;
    float t = TIME * speed;
    // two layers of warped noise drifting against each other
    vec2 q = vec2(fbm(p + vec2(0.0, t)), fbm(p + vec2(5.2, 1.3) - t * 0.7));
    vec2 r = vec2(fbm(p + 3.0 * q + vec2(1.7, 9.2) + 0.5 * t), fbm(p + 3.0 * q + vec2(8.3, 2.8) - 0.4 * t));
    float f = fbm(p + 2.5 * r);
    vec3 col = mix(deep.rgb, violet.rgb, smoothstep(0.25, 0.85, f));
    col = mix(col, teal.rgb, smoothstep(0.3, 0.9, length(q)) * 0.75);
    // soft light where the flow folds
    col += glow * pow(smoothstep(0.55, 1.0, f * f * 1.6 + 0.3 * r.x), 2.0) * vec3(0.72, 0.72, 0.77);
    // darker towards the edges, so lower thirds and logos sit on calm ground
    vec2 d = uv - 0.5;
    col *= 1.0 - vignette * smoothstep(0.25, 0.95, dot(d, d) * 2.2);
    // fine dither: no steps in slow gradients on a big screen
    col += (hash(gl_FragCoord.xy + fract(TIME) * 61.0) - 0.5) / 255.0;
    gl_FragColor = vec4(col, 1.0);
}
