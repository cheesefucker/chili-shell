#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float time;
    float head;
    float tab;
    float gap;
    float lit;
    float corner;
};

#include "dots.glsl"

// The plate of an instrument: black with a lattice, thin edges, knots in the corners, and a
// tab that frays.
bool knot(vec2 p, vec2 at) {
    vec2 d = abs(p - at);
    return max(d.x, d.y) < 1.5;
}

void main() {
    vec2 p = here(), a = area();
    vec3 color = mix(back.rgb, low.rgb, 0.16 - 0.12 * p.y / a.y);
    // Two sources of waves that disturb each other under the lattice.
    vec2 c = floor(p / 2.0) * 2.0;
    float rings = sin(length(c - a * vec2(0.15, 1.2)) * 0.11 - time * 0.9) * sin(length(c - a * vec2(0.9, -0.3)) * 0.13 + time * 0.7);
    if (dither(p / 2.0, 0.34 * smoothstep(0.25, 1.0, rings)))
        color = mix(back.rgb, low.rgb, 0.75);
    if (mod(p.x, 8.0) < 1.0 && mod(p.y, 8.0) < 1.0)
        color = low.rgb;
    if (p.y < head) {
        float row = floor(p.y / 2.0);
        float torn = pow(random(vec2(row, floor(time * 5.0))), 5.0) * 26.0;
        float slant = tab + floor((head - p.y) * 0.5);
        color = mix(back.rgb, low.rgb, 0.3);
        if (p.x < slant || p.x < slant + torn && dither(p / 2.0, 0.6))
            color = ink.rgb;
        else if (p.x > slant + 8.0 && p.x < a.x - gap && p.y > 10.0 && p.y < head - 10.0 && mod(p.x + p.y - floor(time * 6.0), 6.0) < 1.0)
            color = mix(low.rgb, dim.rgb, 0.4);
    }
    // The edge goes around the corners.
    vec2 c_ = abs(p + 0.5 - a * 0.5) - a * 0.5 + corner;
    float away = length(max(c_, 0.0)) + min(max(c_.x, c_.y), 0.0) - corner;
    vec3 edge = lit > 0.5 ? ink.rgb : mix(dim.rgb, ink.rgb, 0.25);
    if (head > 0.0 && p.y == head)
        color = edge * 0.8;
    vec2 q = vec2(min(p.x, a.x - 1.0 - p.x), p.y);
    if (head > 0.0 && knot(q, vec2(2.0, head)))
        color = ink.rgb;
    color = mix(color, edge, clamp(away + 2.5, 0.0, 1.0));
    fragColor = vec4(color, 1.0) * clamp(0.5 - away, 0.0, 1.0) * qt_Opacity;
}
