/*{"ISFVSN": "2", "DESCRIPTION": "a vertex shader of its own (warp.vs) passing a varying"}*/
varying vec2 swirl;
void main() {
  gl_FragColor = vec4(fract(swirl * 3.0), 0.5 + 0.5 * sin(TIME), 1.0);
}
