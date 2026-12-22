#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float lit;
    float corner;
    float edge_;
    float quiet;
};

#include "dots.glsl"

// The plate of an instrument: black with a lattice, and an edge around it. A quiet one is
// only black, for small things that have to be read at a glance.
void main() {
    vec2 p = here(), a = area();
    vec3 color = mix(back.rgb, low.rgb, 0.16 - 0.12 * p.y / a.y);
    if (quiet < 0.5) {
        // Two sources of waves that disturb each other under the lattice.
        vec2 c = floor(p / 2.0) * 2.0;
        float rings = sin(length(c - a * vec2(0.15, 1.2)) * 0.11 - time * 0.9) * sin(length(c - a * vec2(0.9, -0.3)) * 0.13 + time * 0.7);
        if (dither(p / 2.0, 0.34 * smoothstep(0.25, 1.0, rings)))
            color = mix(back.rgb, low.rgb, 0.75);
        if (mod(p.x, 8.0) < 1.0 && mod(p.y, 8.0) < 1.0)
            color = low.rgb;
    }
    // The edge goes around the corners.
    vec2 c_ = abs(p + 0.5 - a * 0.5) - a * 0.5 + corner;
    float away = length(max(c_, 0.0)) + min(max(c_.x, c_.y), 0.0) - corner;
    vec3 edge = lit > 0.5 ? ink.rgb : edge_ < 1.5 ? mix(low.rgb, dim.rgb, 0.4) : mix(dim.rgb, ink.rgb, 0.25);
    color = mix(color, edge, clamp(away + edge_ + 0.5, 0.0, 1.0));
    fragColor = vec4(color, 1.0) * clamp(0.5 - away, 0.0, 1.0) * qt_Opacity;
}
