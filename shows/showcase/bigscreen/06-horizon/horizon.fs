/*{
  "ISFVSN": "2",
  "DESCRIPTION": "Horizon: a glowing grid floor running towards a soft horizon light",
  "CREDIT": "Laterna Live, NeosCon",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.4, "MIN": 0.0, "MAX": 3.0},
    {"NAME": "horizon", "TYPE": "float", "DEFAULT": 0.42, "MIN": 0.2, "MAX": 0.7},
    {"NAME": "density", "TYPE": "float", "DEFAULT": 10.0, "MIN": 3.0, "MAX": 30.0},
    {"NAME": "colA", "TYPE": "color", "DEFAULT": [0.72, 0.72, 0.77, 1.0]},
    {"NAME": "colB", "TYPE": "color", "DEFAULT": [0.55, 0.30, 0.85, 1.0]},
    {"NAME": "colBg", "TYPE": "color", "DEFAULT": [0.149, 0.133, 0.294, 1.0]},
    {"NAME": "glow", "TYPE": "float", "DEFAULT": 0.8, "MIN": 0.0, "MAX": 2.0}
  ]
}*/

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

// a grid line's coverage, antialiased by its screen-space width
float gridLine(float v) {
    float w = fwidth(v);
    float d = abs(fract(v - 0.5) - 0.5);
    return 1.0 - smoothstep(0.0, 1.5 * w, d);
}

void main() {
    vec2 uv = isf_FragNormCoord;
    float aspect = RENDERSIZE.x / RENDERSIZE.y;
    vec3 col = mix(colBg.rgb * 0.5, colBg.rgb, smoothstep(1.0, horizon, uv.y));
    // the light behind the horizon
    vec2 s = (uv - vec2(0.5, horizon)) * vec2(aspect, 1.0);
    col += colB.rgb * glow * (0.5 * exp(-length(s) * 3.0) + 0.6 * exp(-abs(s.y) * 30.0) * exp(-abs(s.x) * 0.8));
    if (uv.y < horizon) {
        // the floor: depth from the distance below the horizon
        float below = horizon - uv.y;
        float z = 0.25 / below;
        float x = (uv.x - 0.5) * aspect * z;
        float g = max(gridLine(x * density * 0.25), gridLine(z * density * 0.25 + TIME * speed));
        float fade = smoothstep(0.0, 0.25, below) * exp(-z * 0.08);
        col += colA.rgb * g * fade * 0.9 + colB.rgb * g * (1.0 - fade) * 0.25 * glow;
    }
    col += (hash(gl_FragCoord.xy + fract(TIME) * 61.0) - 0.5) / 255.0;
    gl_FragColor = vec4(col, 1.0);
}
