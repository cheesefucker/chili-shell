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

#include "dots.glsl"

// A line of the latest values, solid under it.
float item(float i) {
    int n = int(clamp(i, 0.0, count - 1.0));
    mat4 m = n < 16 ? values0 : n < 32 ? values1 : values2;
    n %= 16;
    return clamp(m[n % 4][n / 4], 0.0, 1.0);
}

void main() {
    vec2 p = here(), a = area();
    float step_ = a.x / (count - 1.0);
    float i = p.x / step_, j = (p.x + 1.0) / step_;
    float y0 = mix(item(floor(i)), item(floor(i) + 1.0), fract(i));
    float y1 = mix(item(floor(j)), item(floor(j) + 1.0), fract(j));
    vec2 y = (a.y - 1.0) * (1.0 - vec2(y0, y1));
    vec4 result = vec4(0.0);
    if (p.y >= floor(min(y.x, y.y)) && p.y <= floor(max(y.x, y.y)) + 0.5)
        result = vec4(fill.rgb, 1.0);
    else if (p.y > y.x)
        result = vec4(low.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
