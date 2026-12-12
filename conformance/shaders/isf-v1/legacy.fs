/*{
  "DESCRIPTION": "ISF 1: PERSISTENT_BUFFERS, vv_FragNormCoord, texture2D, varying",
  "PERSISTENT_BUFFERS": ["last"],
  "PASSES": [{"TARGET": "last"}, {}]
}*/
void main() {
  vec2 uv = vv_FragNormCoord;
  if (PASSINDEX == 0) {
    vec4 prev = IMG_NORM_PIXEL(last, uv + vec2(0.004, 0.0));
    float bar = step(abs(uv.y - 0.5 - 0.3 * sin(TIME * 4.0)), 0.03);
    gl_FragColor = max(prev * 0.98, vec4(bar, bar * uv.x, 1.0 - uv.x, 1.0) * bar);
  } else {
    gl_FragColor = vec4(IMG_NORM_PIXEL(last, uv).rgb, 1.0);
  }
}
