#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"
layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float beat;
};

#include "dots.glsl"

// A picture in few colours that slowly melts.
void main() {
    vec2 p = here() * dot_, q = p / size;
    vec2 flow = q * 5.0;
    for (int i = 0; i < 3; i++)
        flow += vec2(sin(flow.y * 1.3 + time * 0.35 + float(i)), cos(flow.x * 1.5 - time * 0.28)) * 0.5;
    vec2 push = vec2(sin(flow.x + flow.y), cos(flow.y - flow.x)) * (0.016 + 0.02 * beat);
    // Rows that slip.
    push.x += step(0.94, random(vec2(floor(p.y / 8.0), floor(time * 1.4)))) * 0.09;
    vec3 c = vec3(texture(source, q + push * 1.5).r, texture(source, q + push).g, texture(source, q + push * 0.5).b);
    float light = dot(c, vec3(0.3, 0.59, 0.11)), b = bayer(here());
    vec3 few = floor(c * 3.0 + b + 0.1) / 3.0;
    vec3 tube = shade(light * 1.25, b);
    vec2 c_ = abs(qt_TexCoord0 * size - size * 0.5) - size * 0.5 + 10.0;
    float away = length(max(c_, 0.0)) - 10.0;
    fragColor = vec4(mix(tube, few, 0.45), 1.0) * clamp(0.5 - away, 0.0, 1.0) * qt_Opacity;
}
