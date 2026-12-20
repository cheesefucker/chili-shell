#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float corner;
    float time;
};

#include "dots.glsl"

void main() {
    vec2 p = here(), q = qt_TexCoord0 * size;
    vec2 c = abs(q - size * 0.5) - size * 0.5 + corner;
    float away = length(max(c, 0.0)) + min(max(c.x, c.y), 0.0) - corner;
    float wave = sin(p.y * 0.16 + sin(p.x * 0.035 + time * 0.5) * 2.4 + sin(p.x * 0.011 - time * 0.3) * 2.0 - time * 0.9);
    vec3 color = fill.rgb * 0.8;
    if (dither(p, 0.55 * smoothstep(0.1, 1.0, wave)))
        color = mix(fill.rgb, dim.rgb, 0.35);
    color = mix(color, mix(fill.rgb, ink.rgb, 0.65), clamp(away + 1.5, 0.0, 1.0));
    fragColor = vec4(color, 1.0) * clamp(0.5 - away, 0.0, 1.0) * qt_Opacity;
}
