/*{
  "ISFVSN": "2",
  "DESCRIPTION": "Bokeh: soft out-of-focus lights drifting upwards in three depths",
  "CREDIT": "cables-native, NeosCon",
  "INPUTS": [
    {"NAME": "speed", "TYPE": "float", "DEFAULT": 0.3, "MIN": 0.0, "MAX": 2.0},
    {"NAME": "density", "TYPE": "float", "DEFAULT": 0.55, "MIN": 0.1, "MAX": 1.0},
    {"NAME": "size", "TYPE": "float", "DEFAULT": 1.0, "MIN": 0.3, "MAX": 2.5},
    {"NAME": "lightA", "TYPE": "color", "DEFAULT": [0.72, 0.72, 0.77, 1.0]},
    {"NAME": "lightB", "TYPE": "color", "DEFAULT": [0.35, 0.55, 0.95, 1.0]},
    {"NAME": "background", "TYPE": "color", "DEFAULT": [0.149, 0.133, 0.294, 1.0]},
    {"NAME": "brightness", "TYPE": "float", "DEFAULT": 0.8, "MIN": 0.0, "MAX": 2.0}
  ]
}*/

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

// one layer: a light per grid cell (some cells empty), drifting up, with a soft rim like a lens
vec3 layer(vec2 p, float cell, float depth) {
    vec3 acc = vec3(0.0);
    vec2 g = p / cell;
    vec2 id0 = floor(g);
    for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec2 id = id0 + vec2(float(i), float(j));
        float h = hash(id + depth * 17.0);
        if (h > density) continue;
        vec2 c = id + vec2(hash(id + 3.1), hash(id + 5.7));
        c.x += 0.25 * sin(TIME * 0.3 + h * 30.0);
        float r = (0.25 + 0.35 * hash(id + 9.3)) * size;
        float d = length(g - c) / r;
        float disc = smoothstep(1.0, 0.85, d) * (0.6 + 0.4 * smoothstep(0.5, 0.95, d));
        float twinkle = 0.75 + 0.25 * sin(TIME * (0.5 + h) + h * 50.0);
        acc += mix(lightA.rgb, lightB.rgb, hash(id + 1.9)) * disc * twinkle;
    }
    return acc;
}

void main() {
    vec2 uv = isf_FragNormCoord;
    vec2 p = gl_FragCoord.xy / RENDERSIZE.y;
    vec3 col = background.rgb * (0.65 + 0.35 * uv.y);
    // far: small and dim, near: large and faint (out of focus)
    col += 0.35 * brightness * layer(p + vec2(0.0, -TIME * speed * 0.03), 0.06, 1.0);
    col += 0.30 * brightness * layer(p + vec2(0.3, -TIME * speed * 0.06), 0.12, 2.0);
    col += 0.18 * brightness * layer(p + vec2(0.7, -TIME * speed * 0.11), 0.24, 3.0);
    col += (hash(gl_FragCoord.xy + fract(TIME) * 61.0) - 0.5) / 255.0;
    gl_FragColor = vec4(col, 1.0);
}
