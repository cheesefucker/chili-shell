#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float level;
    float second;
    vec4 other;
};

#include "dots.glsl"

// A share of the whole as a bar of even marks that is being read.
void main() {
    vec2 p = here(), a = area();
    bool bar = mod(p.x, 4.0) < 3.0;
    vec4 result = vec4(0.0);
    float at = floor(level * a.x);
    if (bar && p.x < at)
        result = vec4(p.y > a.y - 3.0 ? dim.rgb : fill.rgb, 1.0);
    else if (bar && p.x < floor((level + second) * a.x))
        result = vec4(other.rgb, 1.0);
    else if (bar)
        result = vec4(mix(low.rgb, dim.rgb, 0.15), 1.0);
    float ray = mod(time * 34.0, a.x * 1.6);
    if (p.x < at && abs(p.x - ray) < 2.0 || p.x == at)
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
