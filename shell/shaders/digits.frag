#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float cell;
    float colon;
    vec4 upper;
    vec4 lower;
    vec4 roll;
    float seed_;
};

#include "dots.glsl"

// Big digits with a shadow. A digit that changes falls apart into rows.
bool has(int n, vec2 c) {
    if (c.x < 0.0 || c.x > 4.0 || c.y < 0.0 || c.y > 6.0)
        return false;
    int bits = int((c.y < 4.0 ? upper : lower)[n] + 0.5);
    int row = int(c.y < 4.0 ? 3.0 - c.y : 6.0 - c.y);
    return (bits >> (row * 5 + int(4.0 - c.x)) & 1) == 1;
}

bool lit(vec2 p, float way) {
    vec2 pitch = vec2(cell, floor(cell * 1.2));
    float gap = floor(cell * 0.8), wide = cell * 5.0 + gap, hole = colon > 0.0 ? cell * 2.0 : 0.0;
    for (int n = 0; n < 4; n++) {
        float x = float(n) * wide + (n > 1 ? hole : 0.0);
        float row = floor(p.y / pitch.y);
        float torn = random(vec2(row + float(n) * 9.0, floor(seed_ * 30.0))) < roll[n] ? floor((random(vec2(row, floor(seed_ * 30.0) + 7.0)) - 0.5) * cell * 4.0) * way : 0.0;
        vec2 q = p - vec2(x + torn, 0.0);
        if (has(n, vec2(floor(q.x / pitch.x), row)) && mod(p.y, pitch.y) < cell)
            return true;
    }
    if (colon > 0.5) {
        vec2 q = p - vec2(2.0 * wide - gap + cell * 0.8, 0.0);
        float row = floor(p.y / pitch.y);
        return q.x >= 0.0 && q.x < cell * 0.8 && (row == 2.0 || row == 4.0) && mod(p.y, pitch.y) < cell;
    }
    return false;
}

void main() {
    vec2 p = here();
    float away = max(1.0, floor(cell * 0.4));
    vec4 result = vec4(0.0);
    if (lit(p, 1.0))
        result = vec4(fill.rgb, 1.0);
    else if (lit(p - away, -1.0))
        result = vec4(hot.rgb, 1.0);
    fragColor = result * qt_Opacity;
}
