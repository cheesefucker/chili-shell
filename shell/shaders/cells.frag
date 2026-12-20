#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float count;
};

#include "marks.glsl"

// Blocks that fill one by one, for memory.
void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow);
    vec4 result = vec4(0.0);
    float pitch = size.x / count;
    float i = floor(p.x / pitch), x = (i + 0.5) * pitch;
    if (i >= 0.0 && i < count) {
        float v = clamp(level * count - i, 0.0, 1.0);
        vec2 local = p - vec2(x, size.y / 2.0);
        if (v < 0.95) {
            vec2 q = vec2(p.x - x, mod(p.y, 15.0) - 7.5);
            if (p.y < floor(size.y / 15.0) * 15.0)
                result = over(result, lit(dim.rgb, glow), soft(min(slash(q - vec2(-4.5, 0.0)), slash(q - vec2(4.5, 0.0)))) * (1.0 - v));
        }
        if (v > 0.02)
            result = over(result, lit(fill.rgb, glow), soft(box(local, vec2(pitch / 2.0 - 2.0, size.y / 2.0) * v, 6.0)));
    }
    fragColor = result * qt_Opacity;
}
