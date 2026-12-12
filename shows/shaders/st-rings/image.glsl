// Rings drifting outwards; an example Shadertoy-style shader for cables-native.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float r = length(uv);
    float rings = 0.5 + 0.5 * cos(r * 30.0 - iTime * 3.0);
    vec3 col = mix(vec3(0.02, 0.03, 0.08), vec3(0.3, 0.8, 1.0), rings * smoothstep(0.8, 0.0, r));
    fragColor = vec4(col, 1.0);
}
