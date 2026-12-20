#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float now;
    vec4 sky;
};

#include "marks.glsl"

// The light of a day as a hill. What has passed is filled.
void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow);
    vec4 result = vec4(0.0);
    float i = floor(p.x / 10.0), x = i * 10.0 + 5.0, at = now * size.x;
    if (x > 0.0 && x < size.x) {
        float hour = x / size.x * 24.0;
        float light = hour > 5.0 && hour < 21.0 ? sin((hour - 5.0) / 16.0 * 3.1416) : 0.0;
        float h = size.y * (0.1 + 0.74 * light) * shown;
        vec3 color = mix(fill.rgb, sky.rgb, smoothstep(7.5, 9.0, hour) * (1.0 - smoothstep(16.0, 17.5, hour)));
        if (x < at) {
            result = over(result, lit(color, glow), soft(box(p - vec2(x, size.y - h / 2.0), vec2(4.0, h / 2.0), 4.0)));
        } else {
            float row = floor((size.y - p.y) / 15.0);
            if (row >= 0.0 && row * 15.0 < h)
                result = over(result, lit(dim.rgb, glow), soft(slash(p - vec2(x, size.y - row * 15.0 - 7.5))));
        }
    }
    result = over(result, hot.rgb, soft(box(p - vec2(at, size.y / 2.0), vec2(2.5, size.y / 2.0 * shown), 3.0)));
    fragColor = result * qt_Opacity;
}
