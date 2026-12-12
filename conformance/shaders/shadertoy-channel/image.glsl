// iChannel0 from iChannel0.png, iChannelResolution, texture()
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec2 wobble = 0.02 * vec2(sin(uv.y * 20.0 + iTime), cos(uv.x * 20.0 + iTime));
    vec3 c = texture(iChannel0, uv + wobble).rgb;
    fragColor = vec4(c * vec3(1.0, 1.0, iChannelResolution[0].x / 64.0), 1.0);
}
