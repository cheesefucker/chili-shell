#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float grab;
    vec4 sky;
};

#include "marks.glsl"

// Brightness: the rays of a sun over the horizon reach as far as the level.
void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow);
    vec4 result = vec4(0.0);
    float horizon = size.y - 8.0;
    vec2 middle = vec2(size.x / 2.0, horizon - 8.0);
    float most = min(size.x / 2.0 - 20.0, middle.y - 4.0), disc = most * 0.29;
    float reach = disc + 4.0 + (most - disc - 6.0) * level + grab * 6.0;
    vec2 cell = vec2(floor(p.x / 10.0) * 10.0 + 5.0, middle.y - 6.5 - floor((middle.y - p.y) / 14.0) * 14.0);
    float d = length(cell - middle);
    if (cell.y < middle.y && d > disc + 4.0 && d < most) {
        float k = (d - disc - 4.0) / max(reach - disc - 4.0, 1.0);
        if (d < reach + 8.0)
            result = over(result, lit(sky.rgb, glow), soft(dense(p - cell, clamp(k, 0.0, 0.99))) * clamp((reach + 8.0 - d) / 16.0, 0.0, 1.0));
        else if (d > most - 10.0)
            result = over(result, lit(dim.rgb, glow), soft(length(p - cell) - 1.3));
    }
    float body = max(length(p - middle) - disc - grab * 3.0, p.y - middle.y);
    result = over(result, mix(sky.rgb, vec3(1.0), grab * 0.35), soft(body));
    float x = floor(p.x / 10.0) * 10.0 + 5.0;
    if (x > 0.0 && x < size.x)
        result = over(result, lit(x < level * size.x ? sky.rgb : dim.rgb, glow), soft(equals(p - vec2(x, horizon))));
    fragColor = result * qt_Opacity;
}
