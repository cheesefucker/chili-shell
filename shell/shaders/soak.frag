#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    vec2 from;
    float level;
};

#include "dots.glsl"

// The light soaks into a button from the place that was touched.
void main() {
    vec2 p = here(), a = area();
    float far = length(p - from / dot_) / length(a);
    float k = clamp(level * 2.2 - far * 1.2, 0.0, 1.0);
    fragColor = k > 0.97 || dither(p, k) ? vec4(fill.rgb, 1.0) * qt_Opacity : vec4(0.0);
}
