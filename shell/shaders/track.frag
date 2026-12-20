#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float grab;
    float beat;
    float time;
    float seed_;
    float arrive;
};

#include "dots.glsl"

// The position in a track. Every track has a wave of its own.
void main() {
    vec2 p = here(), a = area();
    float count = floor((a.x + 1.0) / 4.0), i = floor(p.x / 4.0), middle = floor(a.y / 2.0);
    float at = floor(level * count * 4.0);
    vec4 result = vec4(0.0);
    if (i < count && mod(p.x, 4.0) < 3.0) {
        bool past = i * 4.0 < at;
        float shape = 0.2 + 0.8 * abs(sin(i * 0.45 + seed_) * cos(i * 0.9 + 1.0 + seed_ * 2.0));
        float far = i - at / 4.0;
        float bounce = past ? 1.0 + 0.3 * beat * sin(time * 7.0 + i * 1.3) * sin(time * 3.1 + i * 0.4) : 1.0;
        float h = (shape * bounce * 0.8 + 0.35 * grab * exp(-far * far / 8.0)) * clamp(arrive * 1.6 - i * 0.012, 0.0, 1.2);
        if (abs(p.y - middle) <= max(1.0, floor(h * a.y * 0.45)))
            result = past ? vec4(fill.rgb, 1.0) : dither(p, 0.6) ? vec4(dim.rgb, 1.0) : vec4(0.0);
    }
    if (p.x >= at - 1.0 && p.x < at + 1.0)
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
