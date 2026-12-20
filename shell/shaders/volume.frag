#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float open_;
};

#include "marks.glsl"

// Marks along the edge of the screen for the volume, from the bottom to the top.
void main() {
    vec4 glow = vec4(0.0);
    vec2 p = qt_TexCoord0 * size;
    vec4 result = vec4(0.0);
    float pitch = size.y / 51.0, at = size.y - pitch * (0.5 + 50.0 * level);
    float y = (floor(p.y / pitch) + 0.5) * pitch;
    float far = (y - at) / 62.0;
    float g = exp(-far * far);
    float length_ = (6.0 + 46.0 * g) * min(1.0, open_);
    float x = size.x - p.x;
    if (y >= at - 2.0) {
        result = over(result, mix(fill.rgb, ink.rgb, g), soft(box(vec2(x - length_ / 2.0 + 3.0, p.y - y), vec2(length_ / 2.0 + 3.0, 6.0), 5.0)));
    } else {
        float column = floor(x / 10.0) * 10.0 + 5.0;
        if (column < length_)
            result = over(result, mix(dim.rgb, ink.rgb, g * 0.6), soft(slash(vec2(column - x, p.y - y))));
    }
    result = over(result, hot.rgb, soft(box(vec2(x - 24.0 * open_, p.y - at), vec2(34.0 * open_, 5.0), 5.0)));
    fragColor = result * qt_Opacity * min(1.0, open_);
}
