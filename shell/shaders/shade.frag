#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float corner;
    // How much space there is around the plate.
    float room;
};

#include "dots.glsl"

// The shadow of a plate, and a dark rim right beside it.
float away(vec2 p, vec2 half_, float r) {
    vec2 c = abs(p) - half_ + r;
    return length(max(c, 0.0)) + min(max(c.x, c.y), 0.0) - r;
}

void main() {
    vec2 p = qt_TexCoord0 * size - size * 0.5, half_ = size * 0.5 - room;
    float soft = 1.0 - smoothstep(-10.0, room - 12.0, away(p - vec2(0.0, 10.0), half_, corner + 8.0));
    float rim = clamp(4.0 - away(p, half_, corner), 0.0, 1.0);
    float dark = max(soft * soft * 0.85, rim * 0.8);
    fragColor = vec4(back.rgb * 0.3, 1.0) * dark * qt_Opacity;
}
