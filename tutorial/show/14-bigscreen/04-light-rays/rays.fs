/*{
  "ISFVSN": "2",
  "DESCRIPTION": "Light rays: slow beams from a light above the stage, through haze",
  "CREDIT": "cables-native, NeosCon",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.15, "MIN": 0.0, "MAX": 1.0},
    {"NAME": "source", "TYPE": "point2D", "DEFAULT": [0.5, 1.15], "MIN": [0.0, 0.5], "MAX": [1.0, 1.5]},
    {"NAME": "beams", "TYPE": "float", "DEFAULT": 9.0, "MIN": 3.0, "MAX": 30.0},
    {"NAME": "spread", "TYPE": "float", "DEFAULT": 0.7, "MIN": 0.1, "MAX": 1.0},
    {"NAME": "light", "TYPE": "color", "DEFAULT": [0.80, 0.78, 0.95, 1.0]},
    {"NAME": "haze", "TYPE": "color", "DEFAULT": [0.149, 0.133, 0.294, 1.0]},
    {"NAME": "brightness", "TYPE": "float", "DEFAULT": 0.9, "MIN": 0.0, "MAX": 2.0}
  ]
}*/

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

void main() {
    vec2 uv = isf_FragNormCoord;
    float aspect = RENDERSIZE.x / RENDERSIZE.y;
    vec2 d = (uv - source) * vec2(aspect, 1.0);
    float dist = length(d);
    // the angle below the light, 0 straight down
    float a = atan(d.x, -d.y);
    float t = TIME * speed;
    float r1 = noise(vec2(a * beams, t));
    float r2 = noise(vec2(a * beams * 2.3 + 4.0, -t * 1.3));
    float rays = pow(r1 * 0.65 + r2 * 0.35, 2.5);
    float cone = smoothstep(spread * 1.2, 0.0, abs(a));
    float fall = 1.0 / (1.0 + dist * dist * 1.5);
    float hazeN = 0.7 + 0.3 * noise(uv * vec2(aspect, 1.0) * 3.0 + vec2(t * 0.5, -t));
    vec3 col = haze.rgb * (0.45 + 0.4 * uv.y);
    col += light.rgb * rays * cone * fall * hazeN * brightness;
    col += light.rgb * 0.25 * brightness * exp(-dist * 4.0);
    col += (hash(gl_FragCoord.xy + fract(TIME) * 61.0) - 0.5) / 255.0;
    gl_FragColor = vec4(col, 1.0);
}
