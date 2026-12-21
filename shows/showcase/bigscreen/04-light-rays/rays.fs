/*{
  "ISFVSN": "2",
  "DESCRIPTION": "Light rays: a lamp in haze, its beams cut by a slowly turning gobo, smoke drifting and dust glinting in them",
  "CREDIT": "Laterna Live, NeosCon",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.3, "MIN": 0.0, "MAX": 1.0},
    {"NAME": "source", "TYPE": "point2D", "DEFAULT": [0.5, 1.02], "MIN": [0.0, 0.3], "MAX": [1.0, 1.5]},
    {"NAME": "beams", "TYPE": "float", "DEFAULT": 9.0, "MIN": 3.0, "MAX": 30.0},
    {"NAME": "spread", "TYPE": "float", "DEFAULT": 0.8, "MIN": 0.1, "MAX": 1.0},
    {"NAME": "light", "TYPE": "color", "DEFAULT": [0.55, 0.78, 1.0, 1.0]},
    {"NAME": "light2", "LABEL": "second light", "TYPE": "color", "DEFAULT": [0.95, 0.32, 0.72, 1.0]},
    {"NAME": "haze", "TYPE": "color", "DEFAULT": [0.07, 0.06, 0.19, 1.0]},
    {"NAME": "smoke", "TYPE": "float", "DEFAULT": 0.7, "MIN": 0.0, "MAX": 1.0},
    {"NAME": "dust", "TYPE": "float", "DEFAULT": 0.6, "MIN": 0.0, "MAX": 1.0},
    {"NAME": "brightness", "TYPE": "float", "DEFAULT": 0.9, "MIN": 0.0, "MAX": 2.0}
  ]
}*/

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) { s += a * noise(p); p = p * 2.03 + 17.0; a *= 0.5; }
    return s;
}

// a gobo: how much light leaves the lamp at angle a. Few wide beams with sharp sides, fine ones inside them;
// "blur" softens the sides (further away from the lamp)
float gobo(float a, float t, float blur) {
    float wide = noise(vec2(a * beams, t));
    float fine = noise(vec2(a * beams * 3.7 + 9.0, -t * 1.7));
    float b = smoothstep(0.5 - blur, 0.5 + blur, wide);
    return b * (0.35 + 0.9 * fine * fine) + 0.05 * wide;
}

void main() {
    vec2 uv = isf_FragNormCoord;
    float aspect = RENDERSIZE.x / RENDERSIZE.y;
    vec2 q = uv * vec2(aspect, 1.0);
    vec2 d = (uv - source) * vec2(aspect, 1.0);
    float dist = length(d);
    float t = TIME * speed;
    // the angle below the lamp, 0 straight down
    float a = atan(d.x, -d.y);
    float cone = smoothstep(spread * 1.35, spread * 0.35, abs(a));
    float blur = 0.05 + 0.13 * dist;
    // two gobos turning against each other, one per colour: where they cross the light mixes
    float r1 = gobo(a + 0.06 * sin(t * 0.7), t * 0.5, blur);
    float r2 = gobo(a * 1.13 + 5.0 - 0.08 * sin(t * 0.5), -t * 0.4 + 7.0, blur);
    // smoke, drifting: the beams are only seen where there is some
    vec2 w = q * 2.2 + vec2(t * 0.35, -t * 0.5);
    float s = fbm(w + 1.2 * vec2(fbm(w * 0.9 + t * 0.2), fbm(w * 0.9 + 31.0 - t * 0.15)));
    float seen = mix(0.6, smoothstep(0.2, 0.8, s) * 1.5, smoke);
    float fall = 1.1 / (1.0 + dist * dist * 1.1);
    vec3 beam = (light.rgb * r1 + light2.rgb * r2 * 0.85) * cone * fall * brightness;

    vec3 col = haze.rgb * (0.35 + 0.35 * uv.y + 0.6 * s * smoke);
    col += beam * seen;
    // dust: specks drifting slowly, lit only inside a beam
    for (int k = 0; k < 2; k++) {
        float n = 26.0 + 22.0 * float(k);
        vec2 g = q * n + vec2(t * 0.9, t * (0.5 + 0.4 * float(k)));
        vec2 c = floor(g);
        float h = hash(c + 40.0 * float(k));
        vec2 at = 0.25 + 0.5 * vec2(hash(c + 1.7), hash(c + 5.1));
        float r = length(g - c - at) / n * 1080.0;               // in pixels of a 1080-line frame
        float glint = 0.4 + 0.6 * sin(TIME * (0.6 + h) + h * 40.0);
        col += beam * dust * step(0.72, h) * max(glint, 0.0) * 2.2 * (1.0 - smoothstep(0.6, 2.4, r));
    }
    // the lamp: a hot core, a halo and a wide flat flare
    vec3 lamp = mix(light.rgb, light2.rgb, 0.3);
    float core = exp(-dist * 26.0) * 1.6 + exp(-dist * 7.0) * 0.5 + 0.12 * exp(-dist * 2.2);
    float flare = exp(-abs(d.y) * 90.0) * exp(-abs(d.x) * 3.0) * 0.45;
    col += (lamp * (core + flare) + vec3(exp(-dist * 34.0))) * brightness;
    // bright parts roll off softly instead of clipping
    col = 1.0 - exp(-col * 1.35);
    col += (hash(gl_FragCoord.xy + fract(TIME) * 61.0) - 0.5) / 160.0;
    gl_FragColor = vec4(col, 1.0);
}
