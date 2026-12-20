#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float power;
};

#include "marks.glsl"

// An empty place: hatch all over. It turns into pluses when something hangs over it.
void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow) - size / 2.0;
    vec2 step_ = vec2(20.0, 22.0);
    vec2 cell = floor(p / step_ + 0.5);
    vec2 local = p - cell * step_;
    vec4 result = vec4(0.0);
    if (abs(cell.x) * step_.x < size.x / 2.0 - 16.0 && abs(cell.y) * step_.y < size.y / 2.0 - 14.0) {
        float k = clamp(power, 0.0, 1.0);
        result = over(result, lit(dim.rgb, glow), soft(slash(local)) * (1.0 - k) * (0.45 + 0.55 * glow.a));
        result = over(result, lit(fill.rgb, glow), soft(plus(local / (1.0 + 0.4 * k))) * k);
    }
    fragColor = result * qt_Opacity;
}
