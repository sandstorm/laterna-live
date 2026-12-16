/*{
  "ISFVSN": "2",
  "DESCRIPTION": "Soft plasma bands; an example ISF generator for cables-native",
  "CREDIT": "cables-native",
  "CATEGORIES": ["Generator"],
  "INPUTS": [
    {"NAME": "speed", "LABEL": "Speed", "TYPE": "float", "DEFAULT": 0.4, "MIN": 0.0, "MAX": 2.0},
    {"NAME": "scale", "LABEL": "Scale", "TYPE": "float", "DEFAULT": 3.0, "MIN": 0.5, "MAX": 12.0},
    {"NAME": "colorA", "LABEL": "Color A", "TYPE": "color", "DEFAULT": [0.05, 0.1, 0.35, 1.0]},
    {"NAME": "colorB", "LABEL": "Color B", "TYPE": "color", "DEFAULT": [0.95, 0.35, 0.2, 1.0]},
    {"NAME": "center", "LABEL": "Center", "TYPE": "point2D", "DEFAULT": [0.5, 0.5], "MIN": [0.0, 0.0], "MAX": [1.0, 1.0]},
    {"NAME": "bands", "LABEL": "Bands", "TYPE": "long", "VALUES": [1, 2, 3], "LABELS": ["one", "two", "three"], "DEFAULT": 2},
    {"NAME": "invert", "LABEL": "Invert", "TYPE": "bool", "DEFAULT": false}
  ]
}*/

void main() {
  vec2 uv = isf_FragNormCoord;
  vec2 p = (uv - center) * vec2(RENDERSIZE.x / RENDERSIZE.y, 1.0) * scale;
  float t = TIME * speed;
  float v = sin(p.x + t) + sin(p.y * 1.3 - t * 0.7) + sin(length(p) * 1.7 + t * 1.3);
  v = 0.5 + 0.5 * sin(v * float(bands));
  if (invert) v = 1.0 - v;
  gl_FragColor = mix(colorA, colorB, v);
}
