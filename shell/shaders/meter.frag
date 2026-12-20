#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    vec4 other;
    float level;
    float second;
};

#include "dots.glsl"

// A share of the whole as bars, a second one after it, and grey for the rest.
void main() {
    vec2 p = here(), a = area();
    float count = floor((a.x + 1.0) / 4.0), i = floor(p.x / 4.0);
    vec4 result = vec4(0.0);
    if (i < count && mod(p.x, 4.0) < 3.0) {
        float at = (i + 0.5) / count;
        if (at < level)
            result = vec4(fill.rgb, 1.0);
        else if (at < level + second)
            result = vec4(other.rgb, 1.0);
        else if (dither(p, 0.5))
            result = vec4(dim.rgb, 1.0);
    }
    fragColor = result * qt_Opacity;
}
