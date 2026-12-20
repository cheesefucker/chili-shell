#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float grab;
    float touch;
};

#include "dots.glsl"

// Bars of a slider. The ones at the level are higher, and they duck under the pointer.
void main() {
    vec2 p = here(), a = area();
    float count = floor((a.x + 1.0) / 4.0), i = floor(p.x / 4.0);
    vec4 result = vec4(0.0);
    if (i < count && mod(p.x, 4.0) < 3.0) {
        float far = i + 0.5 - level * count, near = i - touch / dot_ / 4.0;
        float h = a.y * (0.52 + (0.4 + 0.1 * grab) * exp(-far * far / (5.0 + 8.0 * grab)) - 0.18 * exp(-near * near / 9.0));
        if (p.y >= a.y - floor(h))
            result = far < 0.0 ? vec4(i / count > 0.85 ? hot.rgb : fill.rgb, 1.0) : dither(p, 0.5) ? vec4(dim.rgb, 1.0) : vec4(0.0);
    }
    fragColor = result * qt_Opacity;
}
