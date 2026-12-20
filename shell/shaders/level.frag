#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float grab;
    float time;
};

#include "dots.glsl"

// A value as columns that rise where it ends.
void main() {
    vec2 p = here(), a = area();
    float count = floor((a.x + 1.0) / 3.0), i = floor(p.x / 3.0), at = floor(level * (a.x - 1.0));
    float far = i * 3.0 - at;
    float h = floor((0.42 + 0.06 * sin(i * 0.5 - time * 3.0) + (0.36 + 0.16 * grab) * exp(-far * far / 120.0)) * a.y);
    float g = floor((0.42 + 0.06 * sin(i * 0.5 - time * 3.0 + 1.4) + (0.5 + 0.1 * grab) * exp(-(far + 9.0) * (far + 9.0) / 200.0)) * a.y);
    float up = a.y - 1.0 - p.y;
    vec4 result = vec4(0.0);
    if (i < count && mod(p.x, 3.0) < 2.0) {
        if (p.x <= at && up < h)
            result = vec4(fill.rgb, 1.0);
        else if (p.x <= at && up < g && dither(p, 0.5))
            result = vec4(hot.rgb, 1.0);
        else if (p.x > at && up < h && dither(p, 0.5))
            result = vec4(dim.rgb * 0.8, 1.0);
    }
    if (p.x == at)
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
