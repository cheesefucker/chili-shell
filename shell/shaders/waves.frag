#version 440
#extension GL_GOOGLE_include_directive : require

#include "block.glsl"

layout(std140, binding = 0) uniform buf {
    COMMON
    float level;
    float shake;
    float time;
};

#include "dots.glsl"

// The sound on an oscilloscope.
bool wave(vec2 p, vec2 a, float turns, float shift, float part, float thick) {
    float amp = a.y * 0.43 * part * clamp(level, 0.0, 1.05);
    float y = a.y / 2.0 + sin(p.x * 0.085 * turns + time * turns + shift) * amp + sin(p.x * 0.9 + time * 9.0) * shake * 3.0;
    float slope = abs(cos(p.x * 0.085 * turns + time * turns + shift) * amp * 0.085 * turns) + shake * 2.0;
    return abs(p.y - y) < thick + slope * 0.5;
}

void main() {
    vec2 p = here(), a = area();
    vec3 color = mod(p.x, 9.0) < 1.0 || mod(p.y, 11.0) < 1.0 ? low.rgb : back.rgb;
    if (wave(p, a, 1.7, 0.6, 0.5, 0.55))
        color = dim.rgb;
    if (wave(p, a, 0.8, 1.4, 0.7, 0.55))
        color = hot.rgb;
    if (wave(p, a, 1.0, 0.0, 1.0, 1.05))
        color = fill.rgb;
    if (p.x < 1.0 || p.y < 1.0 || p.x > a.x - 1.5 || p.y > a.y - 1.5)
        color = dim.rgb;
    fragColor = vec4(color, 1.0) * qt_Opacity;
}
