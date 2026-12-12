/*{
  "ISFVSN": "2", "DESCRIPTION": "a persistent 8-bit buffer: a moving dot leaves a fading trail",
  "PASSES": [{"TARGET": "trail", "PERSISTENT": true}, {}]
}*/
void main() {
  vec2 uv = isf_FragNormCoord;
  if (PASSINDEX == 0) {
    vec2 dot = vec2(0.5) + 0.35 * vec2(cos(TIME * 2.0), sin(TIME * 3.0));
    float d = distance(uv * RENDERSIZE / RENDERSIZE.y, dot * RENDERSIZE / RENDERSIZE.y);
    vec4 old = IMG_THIS_PIXEL(trail);
    gl_FragColor = max(old * 0.96, vec4(smoothstep(0.05, 0.03, d)));
  } else {
    gl_FragColor = vec4(IMG_THIS_PIXEL(trail).rgb * vec3(1.0, 0.7, 0.3), 1.0);
  }
}
