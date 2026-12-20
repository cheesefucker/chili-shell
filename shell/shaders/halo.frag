#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float power;
    float press;
    float near_;
    float beat;
};

#include "marks.glsl"

// Characters that shine around a round button when it is on.
void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow) - size / 2.0;
    vec4 result = vec4(0.0);
    vec2 step_ = vec2(10.0, 12.5);
    vec2 cell = floor(p / step_ + 0.5);
    if (abs(cell.x) <= 5.0 && abs(cell.y) <= 2.0) {
        float d = length(cell * vec2(10.0, 18.0));
        float reach = 20.0 + power * 24.0 * press + near_ * 7.0 + beat;
        float k = (d - 20.0) / max(6.0, reach - 18.0);
        if (d >= 21.0) {
            if (k < 1.1)
                result = over(result, lit(fill.rgb, glow), soft(dense(p - cell * step_, clamp(k, 0.0, 0.99))) * clamp((1.1 - k) * 3.0, 0.0, 1.0) * clamp(power * 1.3 + near_ * 0.5, 0.0, 1.0));
            else if (d > 34.0 && d < 46.0)
                result = over(result, lit(dim.rgb, glow), soft(length(p - cell * step_) - 1.2));
        }
    }
    fragColor = result * qt_Opacity;
}
