#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
};

#include "marks.glsl"

// Only the light of the waves, to lay over something else.
void main() {
    vec4 glow;
    warp(qt_TexCoord0 * size, glow);
    fragColor = vec4(glow.rgb, 1.0) * glow.a * 0.4 * shown * qt_Opacity;
}
