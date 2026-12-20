#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float power;
};

#include "dots.glsl"

// An empty place. It lights up when something may be dropped on it.
void main() {
    vec2 p = here();
    float wide = 1.0 + floor(3.0 * power);
    vec3 color = mod(p.x + p.y, 10.0) < wide ? mix(low.rgb, hot.rgb, step(0.3, power)) : back.rgb;
    fragColor = vec4(color, 1.0) * qt_Opacity;
}
