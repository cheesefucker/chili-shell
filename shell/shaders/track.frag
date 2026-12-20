#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float level;
    float grab;
    float beat;
    float seed_;
};

#include "dots.glsl"

// The position in a track. Every track has a wave of its own, and its ghost runs beside it.
float tall(float i, float late) {
    float shape = 0.14 + 0.86 * abs(sin(i * 0.33 + seed_) * cos(i * 0.71 + 1.0 + seed_ * 2.0)) * (0.55 + 0.45 * sin(i * 0.09 + seed_ * 3.0));
    return shape * (1.0 + 0.35 * beat * sin(time * 6.0 + i * 1.3 - late) * sin(time * 2.7 + i * 0.4));
}

void main() {
    vec2 p = here(), a = area();
    float i = floor(p.x / 2.0), middle = floor(a.y / 2.0), at = floor(level * a.x);
    float far = p.x - at, off = abs(p.y - middle);
    float swell = 0.35 * grab * exp(-far * far / 160.0);
    vec4 result = vec4(0.0);
    if (off <= 0.0)
        result = vec4(low.rgb, 1.0);
    if (mod(p.x, 2.0) < 1.0) {
        bool past = p.x < at;
        float h = floor((tall(i, 0.0) * 0.72 + swell) * middle);
        float g = floor((tall(i - 3.0, 1.5) * 0.95 + swell) * middle);
        if (off <= max(h, 1.0))
            result = past ? vec4(ink.rgb, 1.0) : dither(p, 0.7) ? vec4(dim.rgb, 1.0) : vec4(0.0);
        else if (past && off <= g && dither(vec2(i, p.y), 0.6))
            result = vec4(hot.rgb, 1.0);
    }
    if (p.x == at)
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
