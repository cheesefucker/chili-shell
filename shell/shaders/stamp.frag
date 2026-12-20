#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"
layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    COMMON
};

#include "dots.glsl"

vec4 at(vec2 p) {
    return texture(source, p / size);
}

// The icon of a program as it is seen by a machine: its edges, and dots where it is bright.
void main() {
    vec2 p = qt_TexCoord0 * size;
    vec4 c = at(p);
    float reach = max(0.7, size.x / 46.0);
    vec4 dx = at(p + vec2(reach, 0.0)) - at(p - vec2(reach, 0.0));
    vec4 dy = at(p + vec2(0.0, reach)) - at(p - vec2(0.0, reach));
    const vec3 eye = vec3(0.3, 0.55, 0.15);
    float tone = length(vec2(dot(dx.rgb, eye), dot(dy.rgb, eye))) * 2.0 + length(vec3(length(vec2(dx.r, dy.r)), length(vec2(dx.g, dy.g)), length(vec2(dx.b, dy.b)))) * 0.45;
    float edge = smoothstep(0.25, 0.75, tone + length(vec2(dx.a, dy.a)) * 0.9);
    bool lit = dither(here(), dot(c.rgb, eye) * 0.6);
    vec4 inner = vec4(lit ? mix(low.rgb, dim.rgb, 0.45) : back.rgb, 1.0) * (lit ? 0.9 : 0.55);
    fragColor = mix(inner, vec4(ink.rgb, 1.0), edge) * smoothstep(0.2, 0.7, c.a) * qt_Opacity;
}
