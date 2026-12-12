/*{
  "ISFVSN": "2", "DESCRIPTION": "an image input from the folder (pic.png): IMG_THIS_PIXEL, IMG_PIXEL, IMG_SIZE",
  "INPUTS": [{"NAME": "pic", "TYPE": "image"}]
}*/
void main() {
  vec2 uv = isf_FragNormCoord;
  if (uv.x < 0.5) gl_FragColor = IMG_THIS_PIXEL(pic);
  else gl_FragColor = IMG_PIXEL(pic, vec2(uv.x * 2.0 - 1.0, uv.y) * IMG_SIZE(pic)) * vec4(1.0, 1.0, IMG_SIZE(pic).x / 64.0, 1.0);
}
