#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

// A ribbed roller, seen from the side: its ribs are closer to each other at the ends.
layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float at;
    float grab;
};

#include "dots.glsl"

void main() {
    vec2 p = here(), a = area();
    float x = (p.x + 0.5) / a.x * 2.0 - 1.0;
    float round_ = sqrt(max(0.0, 1.0 - x * x * 0.97));
    float turn = asin(x * 0.985) * 9.0 + at * 9.0;
    float rib = fract(turn), number = floor(turn);
    float light = round_ * (rib < 0.45 ? 0.95 : 0.35) * (0.72 + 0.28 * grab);
    // Every ninth has a mark: it is the page.
    vec3 tone = dither(p, light) ? (rib < 0.45 ? dim.rgb : low.rgb) : back.rgb;
    if (mod(number, 9.0) == 4.0 && rib < 0.45 && p.y > a.y * 0.25 && p.y < a.y * 0.75)
        tone = hot.rgb;
    vec4 result = vec4(tone, 1.0);
    if (p.y < 1.0 || p.y > a.y - 2.0)
        result = vec4(mix(back.rgb, dim.rgb, round_), 1.0);
    fragColor = result * qt_Opacity;
}
