/*{
  "ISFVSN": "2", "DESCRIPTION": "audio and audioFFT inputs without audio: the waveform at 0.5, the spectrum at 0",
  "INPUTS": [{"NAME": "wave", "TYPE": "audio", "MAX": 256}, {"NAME": "fft", "TYPE": "audioFFT", "MAX": 128}]
}*/
void main() {
  vec2 uv = isf_FragNormCoord;
  float w = IMG_NORM_PIXEL(wave, vec2(uv.x, 0.5)).r;
  float f = IMG_NORM_PIXEL(fft, vec2(uv.x, 0.5)).r;
  gl_FragColor = vec4(w, f + uv.y * 0.5, IMG_SIZE(wave).x / 512.0, 1.0);
}
