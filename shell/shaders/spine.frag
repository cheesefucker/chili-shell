#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    // Where the pointer is, and how much it is there.
    float touch;
    float near;
};

#include "dots.glsl"

// Beams that run down the bar. They swell beside the pointer.
float beam(float y, float k, float late) {
    vec2 a = area();
    float calm = smoothstep(0.0, 24.0, y) * smoothstep(0.0, 24.0, a.y - y);
    float far = (y - touch / dot_) / 22.0;
    float swell = 0.5 + 0.5 * sin(y * 0.017 - time * 0.35 + k) + 1.1 * near * exp(-far * far);
    return sin(y * (0.075 + 0.02 * k) - time * (1.3 + 0.5 * k) + k * 2.1 + late) * calm * min(swell, 1.3) * (0.72 - 0.16 * k);
}

void main() {
    vec2 p = here(), a = area();
    float middle = floor(a.x / 2.0);
    vec4 result = vec4(0.0);
    if (p.x == middle && mod(p.y, 4.0) < 1.0)
        result = vec4(low.rgb, 1.0);
    for (int k = 2; k >= 0; k--)
        for (int late = 4; late >= 0; late--) {
            float l = float(late) * 0.2;
            vec2 x = middle + vec2(beam(p.y, float(k), l), beam(p.y + 1.0, float(k), l)) * middle * 0.75;
            if (p.x >= floor(min(x.x, x.y)) && p.x <= floor(max(x.x, x.y)) + 0.5 && (late == 0 || dither(p, 0.6 - 0.12 * float(late))))
                result = vec4(k == 0 ? late == 0 ? ink.rgb : hot.rgb : k == 1 ? hot.rgb * 0.8 : dim.rgb, 1.0);
        }
    fragColor = result * qt_Opacity;
}
