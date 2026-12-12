/*{
  "ISFVSN": "2", "DESCRIPTION": "a FLOAT persistent buffer adds 1/512 a frame (8 bit would stall at 0)",
  "PASSES": [{"TARGET": "acc", "PERSISTENT": true, "FLOAT": true}, {}]
}*/
void main() {
  if (PASSINDEX == 0) {
    gl_FragColor = IMG_THIS_PIXEL(acc) + vec4(isf_FragNormCoord.x / 512.0, 1.0 / 512.0, 0.0, 0.0);
  } else {
    gl_FragColor = vec4(IMG_THIS_PIXEL(acc).rg * 2.0, 0.2, 1.0);
  }
}
