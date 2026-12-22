#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float look;
    float part;
    float count;
    mat4 values0;
    mat4 values1;
    mat4 values2;
};

#include "dots.glsl"

// Small instruments: 0 is a beam on a grid, 1 is heat, 2 is cells of memory, 3 is columns.
float item(float i) {
    int n = int(clamp(i, 0.0, count - 1.0));
    mat4 m = n < 16 ? values0 : n < 32 ? values1 : values2;
    n %= 16;
    return clamp(m[n % 4][n / 4], 0.0, 1.0);
}

float beam(float x, float wide) {
    float i = x / wide * (count - 1.0);
    return mix(item(floor(i)), item(floor(i) + 1.0), fract(i));
}

void main() {
    vec2 p = here(), a = area();
    vec4 result = vec4(0.0);
    if (look < 0.5) {
        if (mod(p.x, 8.0) < 1.0 || mod(p.y, 8.0) < 1.0)
            result = vec4(low.rgb * 0.7, 1.0);
        // The beam is followed by what it was.
        for (int k = 4; k >= 0; k--) {
            float late = float(k) * 2.0;
            float y0 = beam(p.x + late, a.x), y1 = beam(p.x + 1.0 + late, a.x);
            float rise = float(k) * (1.5 + sin(time + p.x * 0.08));
            vec2 y = (a.y - 4.0) * (1.0 - vec2(y0, y1) * 0.9) - rise + sin(p.x * 0.5 - time * 6.0) * 0.5;
            if (p.y >= floor(min(y.x, y.y)) && p.y <= floor(max(y.x, y.y)) + 0.5 && (k == 0 || dither(p, 0.75 - 0.14 * float(k))))
                result = vec4(k == 0 ? ink.rgb : mix(hot.rgb, dim.rgb, float(k - 1) / 3.0), 1.0);
        }
    } else if (look < 1.5) {
        vec2 q = p * vec2(0.035, 0.12);
        for (int i = 0; i < 3; i++)
            q += vec2(sin(q.y * 1.7 + time * 0.5 + float(i)), cos(q.x * 1.9 - time * 0.4)) * 0.6;
        float heat = 0.5 + 0.5 * sin(q.y * 3.0 + q.x);
        result = vec4(shade(heat * (0.45 + 0.55 * part), bayer(p)), 1.0);
        if (heat > 1.0 - 0.15 - 0.45 * part && dither(p, 0.85))
            result = vec4(hot.rgb, 1.0);
    } else if (look < 2.5) {
        vec2 c = floor((p - 1.0) / 4.0), in_ = mod(p - 1.0, 4.0);
        float cells = floor((a.x - 1.0) / 4.0), rows = floor((a.y - 1.0) / 4.0);
        if (max(in_.x, in_.y) < 3.0 && c.x < cells && c.x >= 0.0 && c.y >= 0.0 && c.y < rows) {
            float mark = random(c + 3.0), live = random(c + floor(time * 1.5 + mark * 9.0));
            // Filled from the left, so that the share can be seen.
            bool used = (c.x + (c.y + 0.5) / rows) / cells < part;
            if (used)
                result = vec4(live > 0.99 ? hot.rgb : mix(dim.rgb, fill.rgb, 0.45 + 0.55 * live), 1.0);
            else if (in_ == vec2(1.0))
                result = vec4(dim.rgb * 0.7, 1.0);
        }
    } else {
        float c = floor(p.x / 3.0), i = c / floor(a.x / 3.0) * (count - 1.0), up = a.y - 2.0 - p.y;
        float h = floor(item(i) * (a.y - 6.0) / 3.0) * 3.0;
        if (mod(p.x, 3.0) < 2.0 && mod(up, 3.0) < 2.0 && up >= 0.0 && up <= h + 1.0)
            result = vec4(up > a.y * 0.6 ? hot.rgb : up + 3.0 > h && h > 0.0 ? ink.rgb : dim.rgb, 1.0);
    }
    fragColor = result * qt_Opacity;
}
