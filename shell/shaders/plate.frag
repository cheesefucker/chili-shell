#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float head;
    float tab;
    float gap;
    float lit;
};

#include "dots.glsl"

// The plate under everything: a frame with nodes in the corners, and a head with a tab.
bool node(vec2 p, vec2 at) {
    vec2 d = abs(p - at);
    return max(d.x, d.y) < 1.5;
}

void main() {
    vec2 p = here(), a = area();
    vec3 color = dither(p, 0.06) ? low.rgb : back.rgb;
    float top = floor(head / dot_);
    if (top > 0.0 && p.y < top) {
        float slant = floor(tab / dot_) + floor((top - p.y) / 2.0);
        color = back.rgb;
        if (p.x < slant)
            color = fill.rgb;
        else if (p.x > slant + 5.0 && p.x < a.x - floor(gap / dot_) && p.y > 3.0 && p.y < top - 4.0 && mod(p.x + p.y, 4.0) < 1.0)
            color = low.rgb;
    }
    vec3 edge = lit > 0.5 ? ink.rgb : dim.rgb;
    if (p.x < 1.0 || p.y < 1.0 || p.x > a.x - 1.5 || p.y > a.y - 1.5 || top > 0.0 && p.y == top)
        color = edge;
    vec2 q = vec2(p.x < a.x / 2.0 ? p.x : a.x - 1.0 - p.x, p.y);
    if (node(q, vec2(1.0)) || node(q, vec2(1.0, a.y - 2.0)) || top > 0.0 && node(q, vec2(1.0, top)))
        color = ink.rgb;
    fragColor = vec4(color, 1.0) * qt_Opacity;
}
