#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float kind;
    float count;
    float level;
    float time;
    mat4 values0;
    mat4 values1;
    mat4 values2;
};

#include "dots.glsl"

// A small screen. Kinds: 0 a line, 1 columns of dots, 2 cells of memory, 3 heat.
float item(float i) {
    int n = int(clamp(i, 0.0, count - 1.0));
    mat4 m = n < 16 ? values0 : n < 32 ? values1 : values2;
    n %= 16;
    return clamp(m[n % 4][n / 4], 0.0, 1.0);
}

void main() {
    vec2 p = here(), a = area();
    vec2 q = min(p, a - 1.0 - p);
    if (q.x + q.y < 2.0) {
        fragColor = vec4(0.0);
        return;
    }
    vec3 color = back.rgb;
    if (kind < 0.5) {
        if (mod(p.x, 8.0) < 1.0 || mod(p.y - 4.0, 8.0) < 1.0)
            color = low.rgb;
        float step_ = a.x / (count - 1.0);
        float i = p.x / step_;
        float y0 = mix(item(floor(i)), item(floor(i) + 1.0), fract(i));
        float j = (p.x + 1.0) / step_;
        float y1 = mix(item(floor(j)), item(floor(j) + 1.0), fract(j));
        vec2 y = a.y - 5.0 - vec2(y0, y1) * (a.y - 10.0);
        if (p.y >= floor(min(y.x, y.y)) && p.y <= floor(max(y.x, y.y)) + 0.5)
            color = fill.rgb;
        else if (p.y > y.x && dither(p, 0.22))
            color = dim.rgb;
    } else if (kind < 1.5) {
        float i = floor(p.x / 3.0), j = floor((a.y - 4.0 - p.y) / 4.0);
        float v = item(floor(i / floor(a.x / 3.0) * count)) * floor(a.y / 4.0 - 1.0);
        if (j >= 0.0 && j <= v && mod(p.x, 3.0) < 2.0 && mod(a.y - 4.0 - p.y, 4.0) < 2.0)
            color = j > a.y / 4.0 * 0.6 ? hot.rgb : fill.rgb;
    } else if (kind < 2.5) {
        vec2 cells = floor((a - 5.0) / 6.0), c = floor((p - 4.0) / 6.0);
        if (c.x >= 0.0 && c.y >= 0.0 && c.x < cells.x && c.y < cells.y && mod(p.x - 4.0, 6.0) < 4.0 && mod(p.y - 4.0, 6.0) < 4.0) {
            float n = c.x + c.y * cells.x;
            // The used cells are spread about, but their number is right.
            float order = fract(n * 0.618034 + 0.31);
            color = order < level ? fill.rgb : dither(p, 0.35) ? dim.rgb : back.rgb;
        }
    } else {
        float band = floor(p.y / 2.0);
        float v = noise(vec2(band * 0.24, time)) * 0.7 + level * 0.55;
        vec3 tone = v > 0.75 ? hot.rgb : v > 0.45 ? ink.rgb : dim.rgb;
        color = dither(p, 0.15 + 0.75 * noise(vec2(band * 0.6 + 9.0, time * 1.4)) * (0.45 + level)) ? tone : back.rgb;
    }
    if (q.x < 1.0 || q.y < 1.0 || q.x + q.y < 3.0)
        color = dim.rgb;
    fragColor = vec4(color, 1.0) * qt_Opacity;
}
