/*{
  "ISFVSN": "2", "DESCRIPTION": "an IMPORTED picture, tiled",
  "IMPORTED": {"logo": {"PATH": "logo.png"}}
}*/
void main() {
  vec2 uv = fract(isf_FragNormCoord * vec2(3.0, 2.0));
  gl_FragColor = IMG_NORM_PIXEL(logo, uv);
}
