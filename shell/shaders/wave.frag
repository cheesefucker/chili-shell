#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float power;
    float time;
};

#include "dots.glsl"

// Beams on a grid. The sound shakes them.
float beam(float x, float k, float late) {
    float calm = sin(x * 0.045 * (1.0 + k * 0.55) + time * (0.9 + k * 0.4) - late);
    float loud = sin(x * 0.17 + time * 9.0 - late * 2.0 + k * 2.0) * sin(x * 0.06 - time * 4.0 + k);
    return (calm * 0.55 * level + loud * power * 0.6) * (1.0 - k * 0.22);
}

void main() {
    vec2 p = here(), a = area();
    float middle = floor(a.y / 2.0);
    vec4 result = vec4(0.0);
    if (mod(p.x, 8.0) < 1.0 || mod(p.y - middle, 8.0) < 1.0)
        result = vec4(low.rgb * 0.7, 1.0);
    for (int k = 2; k >= 0; k--)
        for (int late = 4; late >= 0; late--) {
            float l = float(late) * 0.16;
            vec2 y = middle - vec2(beam(p.x, float(k), l), beam(p.x + 1.0, float(k), l)) * middle * 0.92;
            if (p.y >= floor(min(y.x, y.y)) && p.y <= floor(max(y.x, y.y)) + 0.5 && (late == 0 || dither(p, 0.6 - 0.12 * float(late))))
                result = vec4(k == 0 ? late == 0 ? fill.rgb : hot.rgb : k == 1 ? hot.rgb * 0.8 : dim.rgb, 1.0);
        }
    fragColor = result * qt_Opacity;
}
