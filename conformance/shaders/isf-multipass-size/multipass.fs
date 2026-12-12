/*{
  "ISFVSN": "2", "DESCRIPTION": "a pass at a quarter size, sampled (bilinear) by the full-size pass",
  "INPUTS": [{"NAME": "div", "TYPE": "float", "DEFAULT": 4, "MIN": 1, "MAX": 8}],
  "PASSES": [{"TARGET": "small", "WIDTH": "floor($WIDTH / $div)", "HEIGHT": "floor($HEIGHT/$div)"}, {}]
}*/
void main() {
  if (PASSINDEX == 0) {
    vec2 p = gl_FragCoord.xy;
    float c = mod(floor(p.x / 4.0) + floor(p.y / 4.0), 2.0);
    gl_FragColor = vec4(c, isf_FragNormCoord, 1.0);
  } else {
    vec4 s = IMG_NORM_PIXEL(small, isf_FragNormCoord);
    gl_FragColor = vec4(s.rgb, 1.0) * vec4(1.0, 1.0, IMG_SIZE(small).x / 160.0, 1.0);
  }
}
