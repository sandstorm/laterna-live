/*{"ISFVSN": "2", "DESCRIPTION": "TIME, TIMEDELTA, FRAMEINDEX, RENDERSIZE"}*/
void main() {
  vec2 uv = isf_FragNormCoord;
  float band = floor(uv.y * 4.0);
  float v = band == 0.0 ? fract(TIME * 0.5) : band == 1.0 ? TIMEDELTA * 30.0 : band == 2.0 ? float(FRAMEINDEX) / 120.0 : RENDERSIZE.x / 1000.0;
  gl_FragColor = vec4(step(uv.x, v), fract(gl_FragCoord.x / 32.0), v, 1.0);
}
