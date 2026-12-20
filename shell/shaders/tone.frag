#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
};

#include "dots.glsl"

// One colour that covers a share of the dots.
void main() {
    fragColor = dither(here(), level) ? vec4(fill.rgb, 1.0) * fill.a * qt_Opacity : vec4(0.0);
}
