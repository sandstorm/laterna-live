/*{
  "ISFVSN": "2", "DESCRIPTION": "every control type as a uniform; case.json sets some",
  "INPUTS": [
    {"NAME": "level", "TYPE": "float", "DEFAULT": 0.25, "MIN": 0, "MAX": 1},
    {"NAME": "tint", "TYPE": "color", "DEFAULT": [0.2, 0.6, 0.9, 1.0]},
    {"NAME": "flip", "TYPE": "bool", "DEFAULT": false},
    {"NAME": "mode", "TYPE": "long", "VALUES": [0, 1, 2], "LABELS": ["a", "b", "c"], "DEFAULT": 0},
    {"NAME": "center", "TYPE": "point2D", "DEFAULT": [0.5, 0.5], "MIN": [0, 0], "MAX": [1, 1]},
    {"NAME": "kick", "TYPE": "event"}
  ]
}*/
void main() {
  vec2 uv = isf_FragNormCoord;
  if (flip) uv.x = 1.0 - uv.x;
  float d = distance(uv * RENDERSIZE / RENDERSIZE.y, center * RENDERSIZE / RENDERSIZE.y);
  float ring = smoothstep(0.02, 0.0, abs(d - level));
  vec3 base = mode == 0 ? vec3(uv, 0.0) : mode == 1 ? vec3(0.0, uv) : vec3(uv.y, 0.0, uv.x);
  gl_FragColor = vec4(mix(base * 0.6, tint.rgb, ring) + (kick ? 0.5 : 0.0), 1.0);
}
