#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float grab;
    float speed;
};

#include "marks.glsl"

// Bars up to the level, hatch after it. The bars near the level grow.
void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow);
    vec4 result = vec4(0.0);
    float at = level * size.x;
    float x = floor(p.x / 10.0) * 10.0 + 5.0;
    if (x > 0.0 && x < size.x) {
        float far = (x - at) / (36.0 + grab * 10.0);
        float lens = exp(-far * far);
        float rest = size.y * 0.11, peak = size.y * (0.5 + 0.28 * grab);
        float h = rest + peak * lens;
        if (x <= at) {
            float d = box(vec2(p.x - x, p.y - (size.y - h / 2.0)), vec2(4.0, h / 2.0), 4.0);
            result = over(result, lit(mix(fill.rgb, ink.rgb, smoothstep(0.3, 0.6, lens)), glow), soft(d));
        } else {
            float row = floor((size.y - p.y) / 15.0);
            float y = size.y - row * 15.0 - 7.5;
            result = over(result, lit(dim.rgb, glow), soft(slash(p - vec2(x, y))) * clamp((h - row * 15.0) / 10.0, 0.0, 1.0) * step(0.0, row));
        }
    }
    float height = size.y * (0.7 + 0.28 * grab);
    float marker = box(vec2(p.x - at, p.y - (size.y - height / 2.0)), vec2(3.0 + speed / 2.0, height / 2.0), 4.0);
    result = over(result, hot.rgb, soft(marker));
    fragColor = result * qt_Opacity;
}
