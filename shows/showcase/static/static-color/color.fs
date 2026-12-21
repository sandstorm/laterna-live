/*{
  "ISFVSN": "2",
  "DESCRIPTION": "One colour over the whole picture: black, unless another one is picked",
  "CREDIT": "Laterna Live",
  "INPUTS": [
    {"NAME": "colA", "TYPE": "color", "DEFAULT": [0.0, 0.0, 0.0, 1.0]}
  ]
}*/

void main() {
    gl_FragColor = vec4(colA.rgb, 1.0);
}
