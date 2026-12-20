#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(binding = 1) uniform sampler2D source;

layout(std140, binding = 0) uniform buf {
    COMMON
    float tone;
};

#include "dots.glsl"

// A picture in the four colours of the screen.
void main() {
    vec2 p = here(), a = area();
    vec4 c = texture(source, (p + 0.5) / a);
    float light = dot(c.rgb, vec3(0.3, 0.59, 0.11)) / max(c.a, 0.01);
    vec3 color = shade(tone + (1.0 - tone) * light, bayer(p));
    fragColor = vec4(color, 1.0) * step(0.4, c.a) * qt_Opacity;
}
