varying vec2 swirl;
void main() {
  isf_vertShaderInit();
  swirl = isf_FragNormCoord.yx * vec2(2.0, 1.0) + vec2(TIME * 0.1, 0.0);
}
