/*{
  "ISFVSN": "2",
  "DESCRIPTION": "Aurora: slow curtains of light over a dark sky",
  "CREDIT": "Laterna Live, NeosCon",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.25, "MIN": 0.0, "MAX": 1.5},
    {"NAME": "curtains", "TYPE": "long", "VALUES": [2, 3, 4, 5], "LABELS": ["2", "3", "4", "5"], "DEFAULT": 3},
    {"NAME": "height", "TYPE": "float", "DEFAULT": 0.55, "MIN": 0.2, "MAX": 0.9},
    {"NAME": "colA", "TYPE": "color", "DEFAULT": [0.10, 0.85, 0.65, 1.0]},
    {"NAME": "colB", "TYPE": "color", "DEFAULT": [0.55, 0.30, 0.85, 1.0]},
    {"NAME": "colBg", "TYPE": "color", "DEFAULT": [0.03, 0.03, 0.08, 1.0]},
    {"NAME": "brightness", "TYPE": "float", "DEFAULT": 1.0, "MIN": 0.0, "MAX": 2.0},
    {"NAME": "stars", "TYPE": "bool", "DEFAULT": true}
  ]
}*/

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(float x) {
    float i = floor(x), f = fract(x);
    return mix(hash(vec2(i, 0.0)), hash(vec2(i + 1.0, 0.0)), f * f * (3.0 - 2.0 * f));
}
float noise2(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

void main() {
    vec2 uv = isf_FragNormCoord;
    float aspect = RENDERSIZE.x / RENDERSIZE.y;
    float x = uv.x * aspect;
    float t = TIME * speed;
    vec3 col = mix(colBg.rgb * 1.6, colBg.rgb, uv.y);
    if (stars) {
        vec2 g = floor(gl_FragCoord.xy / 3.0);
        float s = step(0.997, hash(g)) * (0.5 + 0.5 * sin(TIME * 2.0 + hash(g + 7.0) * 40.0));
        col += s * 0.6 * smoothstep(0.3, 1.0, uv.y);
    }
    for (int k = 0; k < 5; k++) {
        if (k >= curtains) break;
        float fk = float(k);
        // the curtain's lower edge waves slowly; light rises from it and fades upwards
        float edge = height - 0.18 * fk / float(curtains) + 0.08 * sin(x * (1.3 + 0.4 * fk) + t * (0.7 + 0.2 * fk) + fk * 2.1)
                   + 0.05 * (noise(x * 2.5 + t * 0.8 + fk * 10.0) - 0.5);
        float above = uv.y - edge;
        float rays = 0.55 + 0.45 * noise2(vec2(x * 14.0 + fk * 3.0, t * 1.5 + fk));
        float band = exp(-max(above, 0.0) * (5.0 + 2.0 * fk)) * smoothstep(-0.02, 0.01, above);
        vec3 c = mix(colA.rgb, colB.rgb, clamp(above * 3.0, 0.0, 1.0));
        col += c * band * rays * brightness * (0.55 - 0.08 * fk);
    }
    col += (hash(gl_FragCoord.xy + fract(TIME) * 61.0) - 0.5) / 255.0;
    gl_FragColor = vec4(col, 1.0);
}
