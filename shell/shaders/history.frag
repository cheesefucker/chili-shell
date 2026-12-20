#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float count;
    mat4 values0;
    mat4 values1;
    mat4 values2;
};

#include "marks.glsl"

// The latest values as bars, the newest at the right.
float item(float i) {
    int n = int(i);
    mat4 m = n < 16 ? values0 : n < 32 ? values1 : values2;
    n %= 16;
    return m[n % 4][n / 4];
}

void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow);
    vec4 result = vec4(0.0);
    float pitch = size.x / count;
    float i = floor(p.x / pitch), x = (i + 0.5) * pitch;
    if (i >= 0.0 && i < count) {
        float v = clamp(item(i), 0.0, 1.0);
        float h = 5.0 + (size.y - 5.0) * v;
        vec3 color = v < 0.01 ? dim.rgb : mix(fill.rgb, hot.rgb, smoothstep(0.75, 0.95, v) * 0.8);
        result = over(result, lit(color, glow), soft(box(p - vec2(x, size.y - h / 2.0), vec2(min(4.0, pitch / 2.0 - 0.8), h / 2.0), 3.0)));
    }
    fragColor = result * qt_Opacity;
}
