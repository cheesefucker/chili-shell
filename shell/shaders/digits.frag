#version 440
#extension GL_GOOGLE_include_directive : require

// Block digits: every pixel has a spring of its own.
#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float cell;
    float shadow;
    float colonAfter;
    float dots;
    mat4 digit0;
    mat4 digit1;
    mat4 digit2;
    mat4 digit3;
};

#include "marks.glsl"

float bit(int n, int i) {
    mat4 m = n == 0 ? digit0 : n == 1 ? digit1 : n == 2 ? digit2 : digit3;
    return m[i % 4][i / 4];
}

// How much of the pixel is there, and where it is.
float lookup(vec2 p, out vec2 local, out bool dot_) {
    vec2 at = p / cell;
    dot_ = false;
    local = vec2(0.0);
    if (colonAfter > 0.0 && at.x >= colonAfter * 4.0) {
        at.x -= colonAfter * 4.0;
        if (at.x < 1.0) {
            float row = floor(at.y);
            local = (fract(at) - 0.5) * cell;
            dot_ = true;
            return row == 1.0 || row == 3.0 ? dots : 0.0;
        }
        at.x += colonAfter * 4.0 - 2.0;
        if (at.x < colonAfter * 4.0)
            return 0.0;
    }
    int n = int(floor(at.x / 4.0));
    int column = int(floor(at.x)) - n * 4;
    int row = int(floor(at.y));
    if (at.x < 0.0 || n > 3 || column > 2 || row < 0 || row > 4)
        return 0.0;
    local = (fract(at) - 0.5) * cell;
    return max(0.0, bit(n, row * 3 + column));
}

void main() {
    vec4 glow;
    vec2 p = warp(qt_TexCoord0 * size, glow);
    vec4 result = vec4(0.0);
    vec2 local;
    bool dot_;
    if (shadow > 0.0) {
        float v = lookup(p - vec2(cell * 0.55, cell * 0.6), local, dot_);
        float k = min(v, 1.0) * max(1.0, cell / 13.0);
        if (v > 0.05 && !dot_)
            result = over(result, lit(dim.rgb, glow), soft(slash(local / k) * k) * min(v, 1.0));
    }
    float v = lookup(p, local, dot_);
    if (v > 0.03) {
        float s = min(cell, (cell - 1.0) * v);
        float r = cell * (0.22 + (1.0 - min(v, 1.0)) * 0.3);
        result = over(result, lit(fill.rgb, glow), soft(box(local, vec2(s / 2.0), r)));
    }
    fragColor = result * qt_Opacity;
}
