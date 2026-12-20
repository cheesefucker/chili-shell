#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float now;
    float grown;
    float touch;
};

#include "dots.glsl"

// The light of a day as a hill. What has passed is filled.
void main() {
    vec2 p = here(), a = area();
    float count = floor((a.x + 1.0) / 4.0), i = floor(p.x / 4.0), at = floor(now * a.x);
    vec4 result = vec4(0.0);
    if (i < count && mod(p.x, 4.0) < 3.0) {
        float light = max(0.0, sin((i / count * 24.0 - 6.0) / 13.0 * 3.1416));
        float near = i - touch / dot_ / 4.0;
        float h = (3.0 + light * (a.y - 9.0) + 6.0 * exp(-near * near / 4.0)) * clamp(grown * 1.5 - i * 0.01, 0.0, 1.1);
        if (p.y >= a.y - floor(h))
            result = i / count <= now ? vec4(light > 0.0 ? ink.rgb : dim.rgb, 1.0) : dither(p, 0.5) ? vec4(dim.rgb, 1.0) : vec4(0.0);
    }
    if (p.x == at || abs(p.x - at) < 2.5 && p.y < 3.0)
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
