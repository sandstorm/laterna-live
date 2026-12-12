// fragCoord, iResolution, iTime, iFrame; the alpha it writes is ignored (opaque)
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float r = length(uv);
    float a = atan(uv.y, uv.x);
    float v = 0.5 + 0.5 * cos(10.0 * r - 3.0 * iTime + 3.0 * a);
    fragColor = vec4(v, v * uv.x + 0.5, float(iFrame % 60) / 60.0, 0.0);
}
