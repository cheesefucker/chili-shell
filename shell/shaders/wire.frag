#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    COMMON
};

#include "dots.glsl"

// Puts a dark rim around what is drawn, so that it can be seen on any picture.
vec4 dotAt(vec2 p, vec2 a) {
    return texture(source, (p + 0.5) / a);
}

void main() {
    vec2 p = here(), a = area();
    vec4 c = dotAt(p, a);
    float rim = max(max(dotAt(p + vec2(1, 0), a).a, dotAt(p - vec2(1, 0), a).a), max(dotAt(p + vec2(0, 1), a).a, dotAt(p - vec2(0, 1), a).a));
    fragColor = (c.a > 0.5 ? vec4(c.rgb / c.a, 1.0) : vec4(back.rgb, 1.0) * 0.6 * step(0.5, rim)) * qt_Opacity;
}
