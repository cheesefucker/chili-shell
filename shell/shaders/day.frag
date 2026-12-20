#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float now;
    float grown;
};

#include "dots.glsl"

// The light of a day as a hill of moving contours. What has passed is bright.
void main() {
    vec2 p = here(), a = area();
    float x = p.x / a.x, light = max(0.0, sin((x * 24.0 - 6.0) / 13.0 * 3.1416));
    float h = floor((2.0 + light * (a.y - 5.0)) * grown), top = a.y - h, at = floor(now * a.x);
    bool gone = p.x <= at;
    vec4 result = vec4(0.0);
    if (p.y >= top) {
        float deep = (p.y - top) / max(1.0, a.y - 4.0);
        float wave = sin(deep * 22.0 * (0.6 + light) - time * 1.6 + sin(p.x * 0.07 + time * 0.8) * 1.4);
        float level = 0.12 + 0.6 * smoothstep(-0.2, 1.0, wave);
        if (p.y == top || light == 0.0 && mod(p.x, 2.0) < 1.0)
            result = vec4(gone ? ink.rgb : dim.rgb, 1.0);
        else if (light > 0.0 && dither(p, level))
            result = vec4(gone ? mix(dim.rgb, ink.rgb, step(0.45, wave)) : mix(low.rgb, dim.rgb, step(0.3, wave)), 1.0);
    }
    if (p.x == at || abs(p.x - at) < 2.0 && p.y < 2.0)
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
