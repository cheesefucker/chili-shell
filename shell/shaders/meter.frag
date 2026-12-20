#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float second;
    vec4 other;
};

#include "marks.glsl"

// A share of the whole: bars, then hatch. A second share goes after the first one.
void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow);
    vec4 result = vec4(0.0);
    float count = floor(size.x / 10.0);
    float i = floor(p.x / 10.0), x = i * 10.0 + 5.0;
    if (i >= 0.0 && i < count) {
        float f = clamp(level * count - i, 0.0, 1.0);
        float g = clamp((level + second) * count - i, 0.0, 1.0);
        vec2 local = p - vec2(x, size.y / 2.0);
        float k = max(1.0, 15.0 / size.y);
        float all = max(f, g);
        if (all < 1.0)
            result = over(result, lit(dim.rgb, glow), soft(slash(local * k) / k) * (1.0 - all));
        if (g > f)
            result = over(result, lit(other.rgb, glow), soft(box(local, vec2(4.0, size.y / 2.0 * g), 3.0)));
        if (f > 0.0)
            result = over(result, lit(fill.rgb, glow), soft(box(local, vec2(4.0, size.y / 2.0 * f), 3.0)));
    }
    fragColor = result * qt_Opacity;
}
